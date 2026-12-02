<script>
  // The paint brush (APP-009): the metatile chosen from the layout's tilesets, the
  // collision and elevation it writes, and which of the two it paints.
  import { t } from '../lib/i18n.js';
  let { editor } = $props();
  const { brush, sheet } = editor;
  // Cells shrink to fit the panel, never below 16 px (one pixel per pixel).
  let avail = $state(256);
  const CELL = $derived(Math.max(16, Math.min(32, Math.floor(avail / ($sheet?.columns || 8)))));
  const COLLISION = [[0, 'Passable'], [1, 'Blocked'], [2, 'Blocked (2)'], [3, 'Blocked (3)']];

  const b = $derived($brush);
  const s = $derived($sheet);
  const rows = $derived(s ? Math.ceil(s.ids.length / s.columns) : 0);
  const index = $derived(s ? s.ids.indexOf(b.metatile) : -1);
  const hex = (n) => `0x${Number(n).toString(16).toUpperCase().padStart(3, '0')}`;
  const behavior = (i) => { const v = s?.behaviors[i]; return v == null ? '' : s.behavior_names[v] || `0x${v.toString(16)}`; };
  const cellStyle = (i, size) => `background-image:url(${s.image});background-size:${s.columns * size}px ${rows * size}px;`
    + `background-position:-${(i % s.columns) * size}px -${Math.floor(i / s.columns) * size}px`;

  function choose(e) {
    const r = e.currentTarget.getBoundingClientRect();
    const i = Math.floor((e.clientY - r.top) / CELL) * s.columns + Math.floor((e.clientX - r.left) / CELL);
    if (i >= 0 && i < s.ids.length) editor.setBrush({ metatile: s.ids[i], paintMetatile: true });
  }
</script>

<div class="brush">
  <div class="row">
    <span class="swatch" style={s && index >= 0 ? cellStyle(index, 40) : ''} title={hex(b.metatile)}></span>
    <div class="grow">
      <strong class="mono">{hex(b.metatile)}</strong>
      <p class="small muted">{index >= 0 ? behavior(index) || $t('No behaviour') : s ? $t('Not in these tilesets') : $t('Loading tilesets…')}</p>
    </div>
  </div>
  <label class="check"><input type="checkbox" checked={b.paintMetatile} onchange={(e) => editor.setBrush({ paintMetatile: e.currentTarget.checked })} />{$t('Paint the metatile')}</label>
  <label class="check"><input type="checkbox" checked={b.paintAttributes} onchange={(e) => editor.setBrush({ paintAttributes: e.currentTarget.checked })} />{$t('Paint collision and elevation')}</label>
  <div class="row attrs">
    <label class="field grow"><span>{$t('Collision')}</span>
      <select value={b.collision} disabled={!b.paintAttributes} onchange={(e) => editor.setBrush({ collision: Number(e.currentTarget.value) })}>
        {#each COLLISION as [v, label]}<option value={v}>{v} · {$t(label)}</option>{/each}
      </select></label>
    <label class="field grow"><span>{$t('Elevation')}</span>
      <select value={b.elevation} disabled={!b.paintAttributes} onchange={(e) => editor.setBrush({ elevation: Number(e.currentTarget.value) })}>
        {#each Array.from({ length: 16 }, (_, i) => i) as v}<option value={v}>{v}</option>{/each}
      </select></label>
  </div>
  <p class="small muted">{$t('Drag to paint, Shift+drag fills a rectangle, right-click picks a block from the map.')}</p>
</div>

<div class="fit" bind:clientWidth={avail}></div>
{#if s}
  <div class="palette-head small muted">
    <span>{$t('{n} metatiles', { n: s.ids.length })}</span>
    {#if s.problems.length}<span class="warn-text" title={s.problems.join('\n')}>{$t('{n} drawing problems', { n: s.problems.length })}</span>{/if}
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="palette" style:width="{s.columns * CELL}px" style:height="{rows * CELL}px" onclick={choose}
    role="listbox" aria-label={$t('Metatiles')} tabindex="-1">
    <img src={s.image} alt="" width={s.columns * CELL} height={rows * CELL} draggable="false" />
    {#if s.primary_count < s.ids.length}
      <div class="split" style:top="{Math.floor(s.primary_count / s.columns) * CELL}px"
        title={$t('Secondary tileset from here')}></div>
    {/if}
    {#if index >= 0}<div class="chosen" style:left="{(index % s.columns) * CELL}px" style:top="{Math.floor(index / s.columns) * CELL}px"
      style:width="{CELL}px" style:height="{CELL}px"></div>{/if}
  </div>
{:else}
  <p class="small muted"><span class="spin"></span> {$t('Loading tilesets…')}</p>
{/if}

<style>
  .brush { display: grid; gap: 6px; }
  .swatch { width: 40px; height: 40px; flex: none; border: 1px solid var(--border); border-radius: 4px; image-rendering: pixelated; background-color: var(--surface-2); }
  .check { display: flex; gap: 6px; align-items: center; font-size: 12.5px; }
  .attrs { gap: 8px; }
  .attrs select { width: 100%; }
  .palette-head { display: flex; justify-content: space-between; gap: 8px; }
  .fit { height: 0; }
  .palette { position: relative; cursor: pointer; flex: none; background: var(--game-bg); }
  .palette img { position: absolute; inset: 0; image-rendering: pixelated; user-select: none; }
  .split { position: absolute; left: 0; right: 0; border-top: 2px dashed #ffd84a; pointer-events: none; }
  .chosen { position: absolute; pointer-events: none; box-sizing: border-box; border: 2px solid #ffd84a; box-shadow: 0 0 0 1px #000; }
  p { margin: 0; }
</style>
