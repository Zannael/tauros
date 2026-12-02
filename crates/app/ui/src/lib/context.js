// What the user is looking at, sent with each message (AGT-012). Every view
// declares its context the way it declares header actions; the backend formats it
// as the [Tauros View Context] block. Items are `key: value` lines in English for
// the agent; the summary is the chip the user sees and can remove.
//
// Live map, position and the boot point are already in the workspace block
// (APP-003), so the views do not repeat them.
import { kindIndex } from './maps.js';

const hex = (n, width = 3) => `0x${Number(n).toString(16).toUpperCase().padStart(width, '0')}`;
const item = (key, value) => ({ key, value });
const value = (v) => (v == null ? '—' : typeof v === 'object' ? JSON.stringify(v) : String(v));

// Only what the backend reads crosses IPC.
export const toIpc = (ctx) => (ctx ? { view: ctx.view, status: ctx.status, reason: ctx.reason ?? null, items: ctx.items } : null);

// Identifies a context, so a removed chip comes back when the context changes.
export const contextKey = (ctx) => (ctx ? JSON.stringify(toIpc(ctx)) : '');

// The view block as the agent will read it, for the chip's tooltip.
export function preview(ctx) {
  if (!ctx) return '';
  const lines = [`view: ${ctx.view}`, `status: ${ctx.status}${ctx.reason ? ` (${ctx.reason})` : ''}`];
  for (const i of ctx.items) if (i.value != null) lines.push(`${i.key}: ${typeof i.value === 'string' ? i.value : JSON.stringify(i.value)}`);
  return lines.join('\n');
}

// Views that declare nothing more than being open.
export function defaultContext(view, label) {
  return { view, status: 'current', reason: null, items: [], summary: label };
}

export function describeEvent(event, number) {
  const at = `(${event.position.x}, ${event.position.y})`;
  const fields = Object.entries(event).filter(([k]) => !['kind', 'position', 'extensions'].includes(k))
    .concat(Object.entries(event.extensions || {}))
    .map(([k, v]) => `${k}=${value(v)}`);
  if (event.position.elevation != null) fields.unshift(`elevation=${event.position.elevation}`);
  return `${event.kind} #${number} at ${at}: ${fields.join(' ')}`;
}

// Maps view: the open map, the selected tile with its block data, the selected
// event with its number within its kind and fields, overlays and zoom.
export function mapsContext({ map, loading = null, error = null, tile = null, block = null, eventIndex = null, settings, refusal = null, label = 'Maps', editing = null }) {
  if (!map) {
    const reason = loading ? `loading ${loading}` : error ? `could not open ${error.map}: ${error.message}` : 'no map open';
    return { view: 'maps', status: loading ? 'stale' : 'unavailable', reason, items: [], summary: `${label} · ${loading || '—'}` };
  }
  const items = [item('open_map', `${map.id} (${map.width}x${map.height}, tilesets ${map.primary_tileset} + ${map.secondary_tileset})`)];
  if (refusal) items.push(item('open_map_bootable', `no: ${refusal}`));
  if (block) {
    const behavior = block.behaviorName || (block.behavior == null ? 'unknown' : hex(block.behavior, 2));
    items.push(item('selected_tile', `(${block.x}, ${block.y}) metatile ${hex(block.metatile)} collision ${block.collision} (${block.kind}) elevation ${block.elevation} behavior ${behavior}`));
  } else if (tile) {
    items.push(item('selected_tile', `(${tile.x}, ${tile.y})`));
  }
  const event = eventIndex == null ? null : map.events[eventIndex];
  let chip = '';
  if (event) {
    const number = kindIndex(map.events, eventIndex);
    items.push(item('selected_event', describeEvent(event, number)));
    chip = ` · ${event.kind} #${number} (${event.position.x}, ${event.position.y})`;
  } else if (tile) {
    chip = ` · (${tile.x}, ${tile.y})`;
  }
  if (tile && block && !event) {
    const here = map.events.map((e, i) => [e, i]).filter(([e]) => e.position.x === tile.x && e.position.y === tile.y);
    if (here.length) items.push(item('events_on_selected_tile', here.map(([e, i]) => `${e.kind} #${kindIndex(map.events, i)}`).join(', ')));
  }
  // The map tool (APP-009); the brush only while painting.
  if (editing?.tool === 'paint') {
    const b = editing.brush, parts = [];
    if (b.paintMetatile) parts.push(`metatile ${hex(b.metatile)}`);
    if (b.paintAttributes) parts.push(`collision ${b.collision}, elevation ${b.elevation}`);
    items.push(item('tool', `paint (${parts.join(', ') || 'nothing'})`));
  } else if (editing?.tool === 'events') {
    items.push(item('tool', 'events (drag to move, form to edit)'));
  }
  items.push(item('display', `overlay ${settings.overlay}, events ${settings.events ? 'shown' : 'hidden'}, grid ${settings.grid ? 'on' : 'off'}, zoom ${settings.zoom === 'fit' ? 'fit' : `${settings.zoom}x`}${settings.follow ? ', following the game' : ''}`));
  const stale = loading && loading !== map.id;
  return {
    view: 'maps', status: stale ? 'stale' : 'current', reason: stale ? `loading ${loading}` : null, items,
    summary: `${label} · ${map.id}${chip}`,
  };
}

// Emulator view: the game and its state; the open side panel says which tool the
// user is looking at.
export function emulatorContext({ status, panel = null, label = 'Emulator' }) {
  if (!status?.loaded) return { view: 'emulator', status: 'unavailable', reason: 'no game loaded', items: [], summary: `${label} · —` };
  const state = status.mode === 'agent_held' ? 'held by the agent (preview paused)' : status.paused ? 'paused' : status.mode;
  const items = [
    item('game', `${status.rom_name || 'unnamed ROM'}${status.rom_sha256 ? ` (sha256 ${status.rom_sha256.slice(0, 12)})` : ''}`),
    // A running game's frame count changes every frame; only a paused one is stable.
    item('state', `${state}${status.paused ? `, frame ${status.frame_count}` : ''}, speed ${status.speed === 0 ? 'unlimited' : `${status.speed}x`}`),
  ];
  if (panel) items.push(item('side_panel', panel));
  return { view: 'emulator', status: 'current', reason: null, items, summary: `${label} · ${status.rom_name || 'ROM'} · ${state}` };
}

// History view: the change the user is reading.
export function historyContext({ entry, filter = 'all', label = 'History' }) {
  if (!entry) return { view: 'history', status: 'unavailable', reason: 'no change listed', items: [], summary: `${label} · —` };
  const items = [item('selected_change', `${entry.short_commit} ${entry.timestamp} origin ${entry.provenance || entry.origin}: ${entry.summary}`)];
  if (entry.undo_target) items.push(item('selected_change_restores', entry.undo_target.slice(0, 8)));
  if (filter !== 'all') items.push(item('filter', filter));
  return { view: 'history', status: 'current', reason: null, items, summary: `${label} · ${entry.short_commit}` };
}

// Project view: the last build and test run started from this window.
export function projectContext({ name, build = null, tests = null, label = 'Project' }) {
  if (!name) return { view: 'project', status: 'unavailable', reason: 'no project open', items: [], summary: label };
  const at = (r) => r.at.toISOString().slice(11, 19);
  const items = [item('project', name)];
  if (build) {
    const c = build.result?.counts;
    items.push(item('last_build', build.error ? `failed at ${at(build)} UTC: ${build.error.slice(0, 300)}`
      : `${build.ok ? 'succeeded' : 'failed'} at ${at(build)} UTC${c ? `, ${c.errors} errors, ${c.warnings} warnings` : ''}${build.result?.rom_sha256 ? `, ROM ${build.result.rom_sha256.slice(0, 12)}` : ''}`));
    const first = (build.result?.diagnostics || []).find((d) => d.severity === 'error');
    if (first) items.push(item('last_build_first_error', `${first.file || ''}${first.line ? `:${first.line}` : ''} ${first.message}`.trim()));
  } else {
    items.push(item('last_build', 'none from this window in this session'));
  }
  if (tests) {
    const totals = Object.entries(tests.result?.totals || {}).map(([k, v]) => `${k} ${v}`).join(', ');
    const failed = (tests.result?.cases || []).filter((c) => !c.passed).map((c) => c.name).slice(0, 5);
    items.push(item('last_tests', tests.error ? `could not run at ${at(tests)} UTC: ${tests.error.slice(0, 300)}`
      : `${tests.ok ? 'passed' : 'failed'} at ${at(tests)} UTC${totals ? ` (${totals})` : ''}${failed.length ? `; failing: ${failed.join(', ')}` : ''}`));
  }
  const chip = build ? (build.ok && !build.result?.counts?.errors ? ' · build ok' : ' · build failed') : '';
  return { view: 'project', status: 'current', reason: null, items, summary: `${label} · ${name}${chip}` };
}
