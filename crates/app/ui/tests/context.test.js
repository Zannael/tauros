// View context (AGT-012): what each view declares, the chip text and tooltip, the
// removal key, and the block reaching chat_send with the message.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { get } from 'svelte/store';
import { mapsContext, emulatorContext, historyContext, projectContext, defaultContext, contextKey, preview, toIpc } from '../src/lib/context.js';
import { createChat } from '../src/lib/chat.js';

const SETTINGS = { zoom: 2, overlay: 'collision', events: true, grid: false, follow: false };
const MAP = {
  id: 'MAP_ROUTE101', width: 20, height: 20, primary_tileset: 'gTileset_General', secondary_tileset: 'gTileset_Petalburg',
  events: [
    { kind: 'warp', position: { x: 1, y: 1, elevation: 0 }, destination_map: 'MAP_A', destination_warp: 0 },
    { kind: 'npc', position: { x: 4, y: 4, elevation: 3 }, graphics: 'OBJ_EVENT_GFX_BOY_1', local_id: null, script: 'Route101_EventScript_Boy' },
    { kind: 'warp', position: { x: 5, y: 7, elevation: 0 }, destination_map: 'MAP_LITTLEROOT_TOWN', destination_warp: 2, extensions: { note: 'x' } },
  ],
};
const BLOCK = { x: 5, y: 7, metatile: 0x1d4, collision: 0, elevation: 3, behavior: 0x69, behaviorName: 'MB_NON_ANIMATED_DOOR', kind: 'walkable' };
const value = (ctx, key) => ctx.items.find((i) => i.key === key)?.value;

test('maps: a selected warp carries its number within its kind and its fields', () => {
  const ctx = mapsContext({ map: MAP, tile: { x: 5, y: 7 }, block: BLOCK, eventIndex: 2, settings: SETTINGS });
  assert.equal(ctx.view, 'maps');
  assert.equal(ctx.status, 'current');
  assert.equal(value(ctx, 'open_map'), 'MAP_ROUTE101 (20x20, tilesets gTileset_General + gTileset_Petalburg)');
  assert.equal(value(ctx, 'selected_tile'), '(5, 7) metatile 0x1D4 collision 0 (walkable) elevation 3 behavior MB_NON_ANIMATED_DOOR');
  assert.equal(value(ctx, 'selected_event'), 'warp #1 at (5, 7): elevation=0 destination_map=MAP_LITTLEROOT_TOWN destination_warp=2 note=x');
  assert.equal(value(ctx, 'display'), 'overlay collision, events shown, grid off, zoom 2x');
  assert.equal(ctx.summary, 'Maps · MAP_ROUTE101 · warp #1 (5, 7)');
});

test('maps: a tile alone lists the events on it; nothing open or loading is marked', () => {
  const ctx = mapsContext({ map: MAP, tile: { x: 1, y: 1 }, block: { ...BLOCK, x: 1, y: 1 }, settings: SETTINGS });
  assert.equal(value(ctx, 'events_on_selected_tile'), 'warp #0');
  assert.equal(value(ctx, 'selected_event'), undefined);
  assert.equal(ctx.summary, 'Maps · MAP_ROUTE101 · (1, 1)');
  const loading = mapsContext({ map: MAP, loading: 'MAP_B', settings: SETTINGS });
  assert.deepEqual([loading.status, loading.reason], ['stale', 'loading MAP_B']);
  assert.equal(mapsContext({ map: MAP, loading: 'MAP_ROUTE101', settings: SETTINGS }).status, 'current', 'reloading the same map');
  const none = mapsContext({ map: null, settings: SETTINGS });
  assert.deepEqual([none.status, none.reason], ['unavailable', 'no map open']);
  const refused = mapsContext({ map: MAP, settings: SETTINGS, refusal: 'no heal location' });
  assert.equal(value(refused, 'open_map_bootable'), 'no: no heal location');
  const painting = mapsContext({ map: MAP, settings: SETTINGS, editing: { tool: 'paint', brush: { metatile: 0x1d4, collision: 1, elevation: 3, paintMetatile: true, paintAttributes: false } } });
  assert.equal(value(painting, 'tool'), 'paint (metatile 0x1D4)');
  assert.equal(value(mapsContext({ map: MAP, settings: SETTINGS, editing: { tool: 'select' } }), 'tool'), undefined);
});

test('emulator: the game and its state, stable while it runs', () => {
  const running = { loaded: true, mode: 'running', paused: false, speed: 1, frame_count: 100, rom_name: 'pokeemerald.gba', rom_sha256: 'abcdef0123456789' };
  const a = emulatorContext({ status: running, panel: 'viewers' });
  assert.equal(value(a, 'game'), 'pokeemerald.gba (sha256 abcdef012345)');
  assert.equal(value(a, 'state'), 'running, speed 1x');
  assert.equal(value(a, 'side_panel'), 'viewers');
  assert.equal(contextKey(a), contextKey(emulatorContext({ status: { ...running, frame_count: 160, fps: 59.7 }, panel: 'viewers' })));
  assert.equal(value(emulatorContext({ status: { ...running, paused: true, mode: 'paused' } }), 'state'), 'paused, frame 100, speed 1x');
  assert.equal(value(emulatorContext({ status: { ...running, mode: 'agent_held' } }), 'state'), 'held by the agent (preview paused), speed 1x');
  assert.equal(emulatorContext({ status: { loaded: false } }).status, 'unavailable');
});

test('history and project: the selected change, the last build and tests', () => {
  const entry = { commit: 'c'.repeat(40), short_commit: 'ccccccc', timestamp: '2026-12-01T10:00:00Z', summary: 'create_trainer', origin: 'agent-generated', provenance: 'AI-Generated' };
  const h = historyContext({ entry, filter: 'agent' });
  assert.equal(value(h, 'selected_change'), 'ccccccc 2026-12-01T10:00:00Z origin AI-Generated: create_trainer');
  assert.equal(value(h, 'filter'), 'agent');
  assert.equal(historyContext({ entry: null }).status, 'unavailable');

  const at = new Date('2026-12-01T10:11:12Z');
  const p = projectContext({ name: 'demo',
    build: { ok: false, at, result: { counts: { errors: 1, warnings: 2 }, rom_sha256: '', diagnostics: [
      { severity: 'warning', file: 'a.c', line: 1, message: 'w' }, { severity: 'error', file: 'src/b.c', line: 9, message: 'undeclared X' }] } },
    tests: { ok: false, at, result: { totals: { passed: 3, failed: 1 }, cases: [{ name: 'Roxanne', passed: false }, { name: 'ok', passed: true }] } } });
  assert.equal(value(p, 'last_build'), 'failed at 10:11:12 UTC, 1 errors, 2 warnings');
  assert.equal(value(p, 'last_build_first_error'), 'src/b.c:9 undeclared X');
  assert.equal(value(p, 'last_tests'), 'failed at 10:11:12 UTC (passed 3, failed 1); failing: Roxanne');
  assert.equal(p.summary, 'Project · demo · build failed');
  assert.equal(value(projectContext({ name: 'demo' }), 'last_build'), 'none from this window in this session');
});

test('chip tooltip shows the block; only the backend fields cross IPC', () => {
  const ctx = mapsContext({ map: MAP, tile: { x: 5, y: 7 }, block: BLOCK, eventIndex: 2, settings: SETTINGS });
  assert.match(preview(ctx), /^view: maps\nstatus: current\nopen_map: MAP_ROUTE101/);
  assert.deepEqual(Object.keys(toIpc(ctx)), ['view', 'status', 'reason', 'items']);
  assert.equal(toIpc(null), null);
  assert.deepEqual(defaultContext('settings', 'Settings'), { view: 'settings', status: 'current', reason: null, items: [], summary: 'Settings' });
  assert.notEqual(contextKey(ctx), contextKey(mapsContext({ map: MAP, tile: { x: 1, y: 1 }, settings: SETTINGS })), 'a new selection brings the chip back');
});

test('the message carries the view context, or none once removed', async () => {
  const sent = [];
  const ipc = {
    channel: (fn) => ({ fn }),
    invoke: async (cmd, args) => {
      if (cmd === 'chat_send') { sent.push(args); args.onEvent.fn({ type: 'turn_completed', finish_reason: 'completed' }); }
      if (cmd === 'history_list') return [];
      return null;
    },
  };
  let view = mapsContext({ map: MAP, tile: { x: 5, y: 7 }, block: BLOCK, eventIndex: 2, settings: SETTINGS });
  const chat = createChat({ ipc, context: () => ({ map: 'MAP_ROUTE101', x: 5, y: 7, view }) });
  await chat.send('change the destination of this warp');
  assert.deepEqual(sent[0].viewContext, toIpc(view));
  assert.equal(sent[0].text, 'change the destination of this warp');
  assert.equal(get(chat.entries)[0].context, 'Maps · MAP_ROUTE101 · warp #1 (5, 7)');
  view = null;
  await chat.send('and now?');
  assert.equal(sent[1].viewContext, null);
  assert.equal(get(chat.entries).find((e) => e.text === 'and now?').context, null);
});
