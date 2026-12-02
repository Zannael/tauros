// Map editing in the Maps view (APP-009): the active tool, the paint brush and
// palette, strokes drawn at once and saved in the background, and event, resize
// and new map edits. Every write goes to the backend as one change set the
// connector validates, snapshots and records as a manual change in History.
import { writable, get } from 'svelte/store';
import { kindIndex } from './maps.js';

export const TOOLS = ['select', 'paint', 'events'];
export const EVENT_KINDS = ['npc', 'warp', 'trigger', 'background'];
// Fields a source may leave empty (written as null).
const OPTIONAL = { npc: ['local_id', 'movement', 'script', 'visibility_flag'], trigger: ['variable', 'value'], background: ['script'], warp: [] };

// What a new event starts with; Porymap writes the same defaults.
export function newEvent(kind, x, y, map) {
  const position = { x, y, elevation: kind === 'npc' ? 3 : 0 };
  switch (kind) {
    case 'npc': return { kind, local_id: null, graphics: 'OBJ_EVENT_GFX_BOY_1', position, movement: 'MOVEMENT_TYPE_FACE_DOWN', script: null, visibility_flag: null, extensions: {} };
    case 'warp': return { kind, position, destination_map: map, destination_warp: 0, extensions: {} };
    case 'trigger': return { kind, position, variable: 'VAR_TEMP_0', value: '0', script: '0x0', extensions: {} };
    default: return { kind: 'background', background: 'sign', position, script: '0x0', extensions: { player_facing_dir: 'BG_EVENT_PLAYER_FACING_ANY' } };
  }
}

// The editable fields of an event, in source order: [path, value, type, optional].
export function eventFields(event) {
  const out = [];
  for (const [k, v] of Object.entries(event)) {
    if (k === 'kind' || k === 'position' || k === 'extensions') continue;
    out.push([k, v, typeof v === 'number' ? 'number' : 'text', (OPTIONAL[event.kind] || []).includes(k)]);
  }
  for (const [k, v] of Object.entries(event.extensions || {})) {
    if (typeof v === 'object' && v !== null) continue; // lists are kept as they are
    out.push([`extensions.${k}`, v, typeof v === 'number' ? 'number' : typeof v === 'boolean' ? 'boolean' : 'text', false]);
  }
  return out;
}

// Applies form text to a copy of `event`, keeping each field's type.
export function withField(event, path, raw) {
  const copy = { ...event, position: { ...event.position }, extensions: { ...(event.extensions || {}) } };
  const [head, key] = path.includes('.') ? path.split('.') : [null, path];
  const target = head === 'extensions' ? copy.extensions : head === 'position' ? copy.position : copy;
  const before = target[key];
  let value;
  if (typeof before === 'number' || (head === 'position')) {
    if (raw === '' && head === 'position' && key === 'elevation') value = null;
    else { value = Number(raw); if (!Number.isInteger(value)) throw new Error(`${key} must be a whole number`); }
  } else if (typeof before === 'boolean') value = raw === true || raw === 'true';
  else if (raw === '' && (OPTIONAL[event.kind] || []).includes(key)) value = null;
  else value = String(raw);
  target[key] = value;
  return copy;
}

export function createMapEditor({ ipc, maps, project, notify = () => {}, t = (s) => s, isAgentBusy = () => false, history = null }) {
  const tool = writable('select');
  const brush = writable({ metatile: 1, collision: 0, elevation: 3, paintMetatile: true, paintAttributes: true });
  const sheet = writable(null);            // map_metatiles result for the open layout
  const pending = writable({ map: null, cells: new Map() }); // "x,y" → block drawn, not yet saved
  const saving = writable(false);
  const lastEdit = writable(null);         // { commit, summary } of this view's last write
  let stroke = null, timer = null, queued = new Map(), queuedMap = null, sheetFor = null;
  let chain = Promise.resolve(), inFlight = 0, reloadDue = false;
  const show = (cells) => pending.set({ map: queuedMap, cells });

  const blocked = () => {
    if (isAgentBusy()) { notify(t('The agent is working; wait for it or stop it.'), 'error'); return true; }
    if (get(project.operation)) { notify(t('Wait for the running operation to finish.'), 'error'); return true; }
    return false;
  };

  // Edits show at once (the caller changes the view first); writes queue and run
  // one at a time in the background. The map is read again when the queue empties,
  // which also undoes what a refused edit showed.
  async function write(command, args, { reload = true } = {}) {
    inFlight++;
    saving.set(true);
    const mine = chain.then(() => ipc.invoke(command, args)).then(
      (result) => { if (result.commit) lastEdit.set({ commit: result.commit, summary: result.summary }); return result; },
      (err) => { notify(`${t('Edit refused')}: ${err}`, 'error'); return null; });
    chain = mine;
    const result = await mine;
    reloadDue ||= reload || !result;
    if (--inFlight === 0) {
      if (reloadDue) { reloadDue = false; await maps.reload(); }
      if (inFlight === 0) saving.set(false);
    }
    return result;
  }

  // Changes the shown map's events before the save, as the connector will write them.
  function showEvents(change) {
    maps.current.update((m) => (m ? { ...m, events: change([...m.events]) } : m));
  }

  const api = {
    tool, brush, sheet, pending, saving, lastEdit,

    setTool(name) { if (TOOLS.includes(name)) { tool.set(name); if (name === 'paint') api.loadSheet(); } },
    setBrush(change) { brush.update((b) => ({ ...b, ...change })); },

    // The palette follows the open map's layout.
    async loadSheet() {
      const map = get(maps.current);
      if (!map || sheetFor === map.layout) return;
      sheetFor = map.layout;
      try { sheet.set(await ipc.invoke('map_metatiles', { map: map.id })); }
      catch (err) { sheetFor = null; sheet.set(null); notify(`${t('Cannot read the tilesets')}: ${err}`, 'error'); }
    },

    // Copies a block of the map into the brush.
    pick(x, y) {
      const b = maps.block(x, y);
      if (b) api.setBrush({ metatile: b.metatile, collision: b.collision, elevation: b.elevation });
    },

    // The block the brush puts at (x, y), keeping what the brush does not paint.
    blockAt(x, y) {
      const b = maps.block(x, y), br = get(brush);
      if (!b) return null;
      const pend = get(pending).cells.get(`${x},${y}`);
      const base = pend || b;
      return {
        x, y,
        metatile: br.paintMetatile ? br.metatile : base.metatile,
        collision: br.paintAttributes ? br.collision : base.collision,
        elevation: br.paintAttributes ? br.elevation : base.elevation,
      };
    },

    // A stroke paints the tiles it passes; with Shift it fills the rectangle.
    strokeStart(x, y, rect = false) {
      if (blocked()) return;
      const br = get(brush);
      if (!br.paintMetatile && !br.paintAttributes) { notify(t('The brush paints nothing: choose metatile or collision.'), 'info'); return; }
      clearTimeout(timer);
      const map = get(maps.current)?.id;
      if (queued.size && queuedMap !== map) api.flush();   // strokes left on another map
      if (!queued.size) queuedMap = map;
      stroke = { from: { x, y }, last: { x, y }, rect, cells: new Map() };
      api.strokeMove(x, y);
    },
    strokeMove(x, y) {
      if (!stroke) return;
      // A fast drag skips tiles between two mouse events; the line between them is painted.
      const cells = stroke.rect ? rectCells(stroke.from, { x, y }) : lineCells(stroke.last, { x, y });
      stroke.last = { x, y };
      if (stroke.rect) stroke.cells = new Map();
      for (const [cx, cy] of cells) {
        const block = api.blockAt(cx, cy);
        if (block) stroke.cells.set(`${cx},${cy}`, block);
      }
      show(new Map([...queued, ...stroke.cells]));
    },
    strokeEnd() {
      if (!stroke) return;
      for (const [k, b] of stroke.cells) queued.set(k, b);
      stroke = null;
      clearTimeout(timer);
      timer = setTimeout(api.flush, 500);
    },

    // Saves the painted blocks as one change; strokes drawn meanwhile wait for the next.
    async flush() {
      clearTimeout(timer);
      if (stroke || !queued.size) { if (queued.size) timer = setTimeout(api.flush, 300); return; }
      const map = queuedMap, blocks = [...queued.values()];
      queued = new Map();
      const same = (b) => { const now = maps.block(b.x, b.y); return now && now.metatile === b.metatile && now.collision === b.collision && now.elevation === b.elevation; };
      if (map !== get(maps.current)?.id || !blocks.every(same)) await write('map_edit', { map, edit: { op: 'paint', blocks } });
      show(new Map(queued));
      if (queued.size) timer = setTimeout(api.flush, 300);
    },
    hasPending: () => queued.size > 0 || !!stroke,

    // The new event is shown where map.json will list it: after the events of its kind.
    async addEvent(kind, x, y) {
      const map = get(maps.current);
      if (!map || blocked()) return false;
      const event = newEvent(kind, x, y, map.id);
      const index = insertionIndex(map.events, kind);
      showEvents((events) => { events.splice(index, 0, event); return events; });
      maps.selectEvent(index);
      return !!(await write('map_edit', { map: map.id, edit: { op: 'add_event', event } }));
    },

    async updateEvent(index, event) {
      const map = get(maps.current);
      const before = map?.events[index];
      if (!before || blocked()) return false;
      showEvents((events) => { events[index] = event; return events; });
      maps.selectEvent(index);
      return !!(await write('map_edit', { map: map.id, edit: { op: 'update_event', kind: before.kind, index: kindIndex(map.events, index), event } }));
    },

    moveEvent(index, x, y) {
      const event = get(maps.current)?.events[index];
      if (!event || (event.position.x === x && event.position.y === y)) return Promise.resolve(false);
      return api.updateEvent(index, { ...event, position: { ...event.position, x, y } });
    },

    async removeEvent(index) {
      const map = get(maps.current);
      const event = map?.events[index];
      if (!event || blocked()) return false;
      maps.selectedEvent.set(null);
      showEvents((events) => { events.splice(index, 1); return events; });
      return !!(await write('map_edit', { map: map.id, edit: { op: 'remove_event', kind: event.kind, index: kindIndex(map.events, index) } }));
    },

    async resize(width, height, fill) {
      const map = get(maps.current);
      if (!map || blocked()) return false;
      const result = await write('map_edit', { map: map.id, edit: { op: 'resize', width: Number(width), height: Number(height), fill_metatile: fill ?? null } });
      if (result) await project.refresh();
      return !!result;
    },

    options: () => ipc.invoke('map_options'),

    async createMap(spec) {
      if (blocked()) return null;
      const result = await write('map_create', { new: spec }, { reload: false });
      if (!result) return null;
      await project.refresh();
      await maps.open(result.map);
      return result.map;
    },

    // Restores the project to before this view's last edit (a new commit; History keeps both).
    async undo() {
      if (!get(lastEdit) || !history || blocked()) return false;
      await chain;   // edits still saving come first
      const last = get(lastEdit);
      const list = await ipc.invoke('history_list', { limit: 2 }).catch(() => []);
      if (list[0]?.commit !== last.commit || !list[1]) {
        notify(t('Something else changed the project since; restore from History.'), 'info');
        return false;
      }
      saving.set(true);
      try {
        await ipc.invoke('history_undo', { targetCommit: list[1].commit });
        lastEdit.set(null);
        notify(t('Undone: {summary}', { summary: last.summary }), 'success');
        await maps.reload();
        return true;
      } catch (err) {
        notify(`${t('Restore failed')}: ${err}`, 'error');
        return false;
      } finally {
        saving.set(false);
      }
    },
  };
  return api;
}

const KIND_ORDER = ['npc', 'warp', 'trigger', 'background'];

// map.json keeps one array per kind, read back in KIND_ORDER.
function insertionIndex(events, kind) {
  const last = events.findLastIndex((e) => e.kind === kind);
  if (last >= 0) return last + 1;
  const rank = KIND_ORDER.indexOf(kind);
  const after = events.findIndex((e) => KIND_ORDER.indexOf(e.kind) > rank);
  return after < 0 ? events.length : after;
}

function rectCells(a, b) {
  const out = [];
  for (let y = Math.min(a.y, b.y); y <= Math.max(a.y, b.y); y++) {
    for (let x = Math.min(a.x, b.x); x <= Math.max(a.x, b.x); x++) out.push([x, y]);
  }
  return out;
}

function lineCells(a, b) {
  const steps = Math.max(Math.abs(b.x - a.x), Math.abs(b.y - a.y));
  const out = [];
  for (let i = 0; i <= steps; i++) {
    const f = steps ? i / steps : 0;
    out.push([Math.round(a.x + (b.x - a.x) * f), Math.round(a.y + (b.y - a.y) * f)]);
  }
  return out;
}
