// Map editor controller (APP-009) against mocked IPC: strokes drawn at once and
// saved as one change, the brush and picker, rectangle fills, event edits
// addressed within their kind, resize, new maps, undo and the busy guards.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { get } from 'svelte/store';
import { createProject } from '../src/lib/project.js';
import { createMaps } from '../src/lib/maps.js';
import { createMapEditor, newEvent, eventFields, withField } from '../src/lib/mapedit.js';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function mapData() {
  return {
    id: 'MAP_A', layout: 'LAYOUT_A', width: 4, height: 3, refusal: null, metatiles: Array(12).fill(1), collision: Array(12).fill(0),
    elevation: Array(12).fill(3), behaviors: Array(12).fill(0), behavior_names: {}, connections: [],
    events: [
      { kind: 'warp', position: { x: 0, y: 0, elevation: 0 }, destination_map: 'MAP_B', destination_warp: 0, extensions: {} },
      { kind: 'npc', local_id: null, graphics: 'G', position: { x: 1, y: 1, elevation: 3 }, movement: null, script: null, visibility_flag: null, extensions: { trainer_type: 'TRAINER_TYPE_NONE', movement_range_x: 1 } },
      { kind: 'warp', position: { x: 2, y: 2, elevation: 0 }, destination_map: 'MAP_C', destination_warp: 1, extensions: {} },
    ],
  };
}

function setup({ busy = false, slow = 0 } = {}) {
  const calls = [], notes = [];
  let running = 0, overlapped = false;
  let map = mapData(), history = [{ commit: 'c0' }];
  const ipc = {
    invoke: async (cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === 'project_info') return { maps: ['MAP_A'], path: '/p', built: true, map: 'MAP_A', x: 0, y: 0,
        map_bounds: [{ id: 'MAP_A', width: 4, height: 3, default_x: 0, default_y: 0, bootable: true, refusal: null }] };
      if (cmd === 'map_view') return JSON.parse(JSON.stringify(map));
      if (cmd === 'boot_point_check') return { ok: true };
      if (cmd === 'map_metatiles') return { layout: 'LAYOUT_A', ids: [0, 1, 2, 512], columns: 8 };
      if (cmd === 'map_edit') {
        const { edit } = args;
        if (running++) overlapped = true;
        await sleep(slow);
        running--;
        if (edit.op === 'paint') for (const b of edit.blocks) { const i = b.y * map.width + b.x; map.metatiles[i] = b.metatile; map.collision[i] = b.collision; map.elevation[i] = b.elevation; }
        if (edit.op === 'remove_event' && edit.index > 5) throw new Error('MAP_A has no warp #9');
        const commit = `c${history.length}`;
        history = [{ commit }, ...history];
        return { summary: `edit ${edit.op}`, commit, touched: [], map: args.map };
      }
      if (cmd === 'map_create') return { summary: 'Create map', commit: 'cn', touched: [], map: 'MAP_NEW' };
      if (cmd === 'history_list') return history.slice(0, args.limit);
      if (cmd === 'history_undo') return { undo_commit: 'u1' };
      return null;
    },
  };
  const notify = (text, kind) => notes.push([text, kind]);
  const project = createProject({ ipc, notify });
  const maps = createMaps({ ipc, project, notify });
  const editor = createMapEditor({ ipc, maps, project, notify, isAgentBusy: () => busy, history: {} });
  return { project, maps, editor, calls, notes, overlapped: () => overlapped, edits: () => calls.filter(([c]) => c === 'map_edit').map(([, a]) => a) };
}

test('a stroke shows at once and is saved as one change', async () => {
  const { project, maps, editor, edits } = setup();
  await project.refresh();
  await maps.open('MAP_A');
  editor.setBrush({ metatile: 512, collision: 1, elevation: 0 });
  editor.strokeStart(0, 0);
  editor.strokeMove(1, 0);
  editor.strokeMove(1, 0);
  assert.equal(get(editor.pending).cells.size, 2);
  // A jump of three tiles paints the tiles in between.
  editor.strokeMove(3, 2);
  assert.deepEqual([...get(editor.pending).cells.keys()], ['0,0', '1,0', '2,1', '3,2']);
  editor.strokeMove(1, 0);
  assert.equal(get(editor.pending).map, 'MAP_A');
  editor.strokeEnd();
  assert.equal(edits().length, 0, 'saved after a pause, not per tile');
  await editor.flush();
  assert.deepEqual(edits()[0].edit.blocks.slice(0, 2), [
    { x: 0, y: 0, metatile: 512, collision: 1, elevation: 0 }, { x: 1, y: 0, metatile: 512, collision: 1, elevation: 0 }]);
  assert.deepEqual(edits().map((e) => [e.map, e.edit.op, e.edit.blocks.length]), [['MAP_A', 'paint', 4]]);
  assert.equal(get(editor.pending).cells.size, 0);
  assert.equal(maps.block(1, 0).metatile, 512, 'the map was read again');
  assert.equal(get(editor.lastEdit).commit, 'c1');
  // The same blocks again are not sent.
  editor.strokeStart(0, 0); editor.strokeEnd(); await editor.flush();
  assert.equal(edits().length, 1);
});

test('the brush paints only what it is set to; Shift fills a rectangle; the picker copies', async () => {
  const { project, maps, editor, edits } = setup();
  await project.refresh();
  await maps.open('MAP_A');
  editor.setBrush({ metatile: 2, collision: 1, elevation: 7, paintMetatile: false });
  editor.strokeStart(1, 0, true);
  editor.strokeMove(2, 1);
  editor.strokeEnd();
  await editor.flush();
  const blocks = edits()[0].edit.blocks;
  assert.equal(blocks.length, 4);
  assert.ok(blocks.every((b) => b.metatile === 1 && b.collision === 1 && b.elevation === 7));
  editor.pick(1, 1);
  assert.deepEqual(get(editor.brush).metatile, 1);
  editor.setBrush({ paintMetatile: false, paintAttributes: false });
  editor.strokeStart(0, 0);
  assert.equal(get(editor.pending).cells.size, 0, 'an empty brush does not start');
});

test('events are edited by kind and number, moved and removed', async () => {
  const { project, maps, editor, edits, notes } = setup();
  await project.refresh();
  await maps.open('MAP_A');
  // The third event is warp #1.
  await editor.moveEvent(2, 3, 2);
  assert.deepEqual(edits()[0].edit, { op: 'update_event', kind: 'warp', index: 1,
    event: { kind: 'warp', position: { x: 3, y: 2, elevation: 0 }, destination_map: 'MAP_C', destination_warp: 1, extensions: {} } });
  assert.equal(await editor.moveEvent(0, 0, 0), false, 'no move to the same tile');
  await editor.addEvent('trigger', 2, 1);
  assert.deepEqual(edits()[1].edit.event, newEvent('trigger', 2, 1, 'MAP_A'));
  await editor.removeEvent(1);
  assert.deepEqual(edits()[2].edit, { op: 'remove_event', kind: 'npc', index: 0 });
  // A refused edit is reported and the map read again.
  await editor.updateEvent(0, { ...mapData().events[0] });
  assert.equal(edits().length, 4);
  await editor.resize(6, 3, 2);
  assert.deepEqual(edits()[4].edit, { op: 'resize', width: 6, height: 3, fill_metatile: 2 });
  assert.ok(!notes.some(([, k]) => k === 'error'), JSON.stringify(notes));
});

test('event fields keep their types', () => {
  const npc = mapData().events[1];
  assert.deepEqual(eventFields(npc).map(([k, , type, optional]) => [k, type, optional]), [
    ['local_id', 'text', true], ['graphics', 'text', false], ['movement', 'text', true], ['script', 'text', true],
    ['visibility_flag', 'text', true], ['extensions.trainer_type', 'text', false], ['extensions.movement_range_x', 'number', false]]);
  assert.equal(withField(npc, 'script', '').script, null);
  assert.equal(withField(npc, 'script', 'Foo').script, 'Foo');
  assert.equal(withField(npc, 'extensions.movement_range_x', '2').extensions.movement_range_x, 2);
  assert.equal(withField(npc, 'position.x', '3').position.x, 3);
  assert.equal(npc.position.x, 1, 'the original is untouched');
  assert.throws(() => withField(npc, 'position.y', 'a'));
  const warp = mapData().events[0];
  assert.equal(withField(warp, 'destination_warp', '4').destination_warp, 4);
});

test('undo restores before the last edit, only while it is the latest', async () => {
  const { project, maps, editor, calls, notes } = setup();
  await project.refresh();
  await maps.open('MAP_A');
  editor.setBrush({ metatile: 2 });
  editor.strokeStart(0, 0); editor.strokeEnd(); await editor.flush();
  assert.equal(await editor.undo(), true);
  assert.deepEqual(calls.find(([c]) => c === 'history_undo')[1], { targetCommit: 'c0' });
  assert.equal(await editor.undo(), false, 'nothing left to undo');
  assert.ok(notes.some(([text]) => text.startsWith('Undone')));
});

test('nothing is written while the agent works; new maps open after creation', async () => {
  const { project, maps, editor, edits, calls } = setup({ busy: true });
  await project.refresh();
  await maps.open('MAP_A');
  editor.strokeStart(0, 0); editor.strokeEnd();
  await sleep(0);
  assert.equal(await editor.addEvent('npc', 1, 1), false);
  assert.equal(edits().length, 0);
  const ok = setup();
  await ok.project.refresh();
  assert.equal(await ok.editor.createMap({ name: 'New' }), 'MAP_NEW');
  assert.ok(ok.calls.some(([c, a]) => c === 'map_view' && a.map === 'MAP_NEW'));
  assert.ok(!calls.some(([c]) => c === 'map_create'));
});

test('a dropped event lands at once; saves queue and the map is read once', async () => {
  const { project, maps, editor, edits, calls, overlapped } = setup({ slow: 30 });
  await project.refresh();
  await maps.open('MAP_A');
  const reads = () => calls.filter(([c]) => c === 'map_view').length;
  const before = reads();
  const first = editor.moveEvent(2, 3, 2);
  // Shown and selected before the backend answers.
  assert.deepEqual(get(maps.current).events[2].position, { x: 3, y: 2, elevation: 0 });
  assert.equal(get(maps.selectedEvent), 2);
  assert.equal(get(editor.saving), true);
  const second = editor.moveEvent(1, 0, 2);
  const added = editor.addEvent('npc', 3, 0);
  // A new NPC is listed after the NPCs, as map.json reads back.
  assert.equal(get(maps.current).events[2].kind, 'npc');
  assert.deepEqual(get(maps.current).events[2].position, { x: 3, y: 0, elevation: 3 });
  assert.deepEqual(await Promise.all([first, second, added]), [true, true, true]);
  assert.equal(overlapped(), false, 'one write at a time');
  assert.deepEqual(edits().map((e) => [e.edit.op, e.edit.kind ?? e.edit.event.kind, e.edit.index ?? null]),
    [['update_event', 'warp', 1], ['update_event', 'npc', 0], ['add_event', 'npc', null]]);
  assert.equal(reads() - before, 1, 'read again once, after the last save');
  assert.equal(get(editor.saving), false);
});
