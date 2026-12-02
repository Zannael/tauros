<script>
  // Edits the selected event's position and fields (APP-009); Apply records one
  // manual change, Delete asks for a second click.
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import { eventFields, withField } from '../lib/mapedit.js';
  import { t } from '../lib/i18n.js';
  let { editor, event, index, maps = [], disabled = false } = $props();
  let draft = $state(null);
  let problem = $state('');
  let armed = $state(false);
  let armTimer;

  // A new selection (or the map read again) restarts the form.
  $effect(() => { const e = event; untrack(() => { draft = structuredClone(e); problem = ''; armed = false; }); });

  const changed = $derived(draft && JSON.stringify(draft) !== JSON.stringify(event));
  const fields = $derived(draft ? eventFields(draft) : []);

  function set(path, raw) {
    try { draft = withField(draft, path, raw); problem = ''; }
    catch (err) { problem = err.message; }
  }
  async function apply(e) {
    e.preventDefault();
    if (problem || !changed) return;
    await editor.updateEvent(index, $state.snapshot(draft));
  }
  function remove() {
    if (!armed) { armed = true; clearTimeout(armTimer); armTimer = setTimeout(() => (armed = false), 5000); return; }
    armed = false;
    editor.removeEvent(index);
  }
</script>

{#if draft}
<form class="form" onsubmit={apply}>
  <div class="row pos">
    {#each [['x', 'X'], ['y', 'Y'], ['elevation', 'Elevation']] as [k, label]}
      <label class="field grow"><span>{$t(label)}</span>
        <input type="number" min="0" value={draft.position[k] ?? ''} {disabled} onchange={(e) => set(`position.${k}`, e.currentTarget.value)} /></label>
    {/each}
  </div>
  {#each fields as [path, value, type, optional] (path)}
    <label class="field"><span class="mono">{path.replace('extensions.', '')}{optional ? ` (${$t('optional')})` : ''}</span>
      {#if type === 'boolean'}
        <select value={String(value)} {disabled} onchange={(e) => set(path, e.currentTarget.value)}><option value="true">true</option><option value="false">false</option></select>
      {:else}
        <input type={type === 'number' ? 'number' : 'text'} class="mono" value={value ?? ''} {disabled}
          list={path === 'destination_map' ? 'tauros-map-ids' : undefined} onchange={(e) => set(path, e.currentTarget.value)} />
      {/if}
    </label>
  {/each}
  {#if problem}<p class="small error-text">{problem}</p>{/if}
  <div class="row actions">
    <button type="submit" class="primary" disabled={disabled || !changed || !!problem}><Icon name="check" size={15} />{$t('Apply')}</button>
    <button type="button" disabled={disabled || !changed} onclick={() => { draft = structuredClone(event); problem = ''; }}>{$t('Revert')}</button>
    <span class="grow"></span>
    <button type="button" class:danger={armed} {disabled} onclick={remove} title={$t('Remove this event')}>
      <Icon name="x" size={15} />{armed ? $t('Click again to remove') : $t('Remove')}</button>
  </div>
</form>
<datalist id="tauros-map-ids">{#each maps as id}<option value={id}></option>{/each}</datalist>
{/if}

<style>
  .form { display: grid; gap: 6px; }
  .form input, .form select { width: 100%; min-width: 0; }
  .pos { gap: 6px; }
  .pos .field { min-width: 0; }
  .actions { gap: 6px; flex-wrap: wrap; }
  .danger { background: var(--err-soft); color: var(--err); }
  p { margin: 0; }
</style>
