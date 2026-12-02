<script>
  // Resize the open map's layout, or create a map (APP-009). Both write one
  // manual change; a new map opens when it is created.
  import { onMount } from 'svelte';
  import { t } from '../lib/i18n.js';
  let { editor, kind, map = null, onclose } = $props();
  let dialog;
  let busy = $state(false);
  let options = $state(null);
  let problem = $state('');
  let width = $state(map?.width ?? 20), height = $state(map?.height ?? 20);
  let fill = $state(true);
  let name = $state(''), group = $state(''), layout = $state('');
  let primary = $state('gTileset_General'), secondary = $state('gTileset_Petalburg');

  onMount(async () => {
    dialog.showModal();
    if (kind !== 'new') return;
    try {
      options = await editor.options();
      group = options.groups.includes('gMapGroup_TownsAndRoutes') ? 'gMapGroup_TownsAndRoutes' : options.groups[0] || '';
    } catch (err) { problem = `${err}`; }
  });

  const reused = $derived(options?.layouts.find((l) => l.id === layout) || null);
  const brush = editor.brush;
  const valid = $derived(Number.isInteger(Number(width)) && Number.isInteger(Number(height)) && width > 0 && height > 0
    && (kind === 'resize' || /^[A-Za-z][A-Za-z0-9_]*$/.test(name.trim())));

  async function submit(e) {
    e.preventDefault();
    if (!valid || busy) return;
    busy = true;
    const ok = kind === 'resize'
      ? await editor.resize(width, height, fill ? $brush.metatile : null)
      : await editor.createMap({ name: name.trim(), group: group || null, layout: layout || null,
          width: Number(reused?.width ?? width), height: Number(reused?.height ?? height),
          primary_tileset: reused ? null : primary, secondary_tileset: reused ? null : secondary });
    busy = false;
    if (ok) close();
  }
  function close() { dialog?.close(); onclose(); }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="card" onclose={onclose} onkeydown={(e) => e.key === 'Escape' && close()}>
  <form onsubmit={submit}>
    <h2>{kind === 'resize' ? $t('Resize {map}', { map: map?.id }) : $t('New map')}</h2>
    {#if kind === 'resize'}
      <p class="small muted">{$t('The top-left corner stays; growing adds blocks at the right and bottom, shrinking drops them. Every map on {layout} follows.', { layout: map?.layout })}</p>
    {:else}
      <label class="field"><span>{$t('Name')}</span><input bind:value={name} placeholder="TaurosMeadow" required /></label>
      <label class="field"><span>{$t('Group')}</span>
        <select bind:value={group}>{#each options?.groups || [] as g}<option value={g}>{g.replace(/^gMapGroup_/, '')}</option>{/each}</select></label>
      <label class="field"><span>{$t('Layout')}</span>
        <select bind:value={layout}><option value="">{$t('A new layout')}</option>
          {#each options?.layouts || [] as l (l.id)}<option value={l.id}>{l.id} · {l.width}×{l.height}</option>{/each}</select></label>
    {/if}
    {#if kind === 'resize' || !reused}
      <div class="row">
        <label class="field grow"><span>{$t('Width')}</span><input type="number" min="1" max="255" bind:value={width} /></label>
        <label class="field grow"><span>{$t('Height')}</span><input type="number" min="1" max="255" bind:value={height} /></label>
      </div>
    {/if}
    {#if kind === 'new' && !reused}
      <label class="field"><span>{$t('Primary tileset')}</span>
        <select bind:value={primary}>{#each options?.primary_tilesets || [primary] as s}<option value={s}>{s}</option>{/each}</select></label>
      <label class="field"><span>{$t('Secondary tileset')}</span>
        <select bind:value={secondary}>{#each options?.secondary_tilesets || [secondary] as s}<option value={s}>{s}</option>{/each}</select></label>
    {/if}
    {#if kind === 'resize'}
      <label class="check"><input type="checkbox" bind:checked={fill} />{$t('Fill new blocks with the brush metatile')}</label>
    {:else}
      <p class="small muted">{$t('The map starts with no events; header values (music, weather, type) take the defaults Porymap uses.')}</p>
    {/if}
    {#if problem}<p class="small error-text">{problem}</p>{/if}
    <div class="row actions">
      <span class="grow"></span>
      <button type="button" onclick={close}>{$t('Cancel')}</button>
      <button type="submit" class="primary" disabled={!valid || busy}>{#if busy}<span class="spin"></span>{/if}
        {kind === 'resize' ? $t('Resize') : $t('Create')}</button>
    </div>
  </form>
</dialog>

<style>
  dialog { width: min(440px, calc(100vw - 32px)); padding: 0; border: 1px solid var(--border); color: var(--text); background: var(--surface); }
  dialog::backdrop { background: rgba(0, 0, 0, .45); }
  form { display: grid; gap: 10px; padding: 16px; }
  form input:not([type=checkbox]), form select { width: 100%; }
  .check { display: flex; gap: 6px; align-items: center; font-size: 12.5px; }
  .actions { gap: 8px; }
  h2 { margin: 0; font-size: 16px; }
  p { margin: 0; }
</style>
