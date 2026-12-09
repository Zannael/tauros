<script>
  import { onDestroy, tick, untrack } from 'svelte';
  import { get } from 'svelte/store';
  import { chat, ipc, leaveView, maps, navigate, project, storyRefresh, storySelection, viewActions, viewContext } from '../lib/app.js';
  import { t } from '../lib/i18n.js';
  import TrainerForm from '../components/TrainerForm.svelte';
  import PoryEditor from '../components/PoryEditor.svelte';
  import IdListField from '../components/IdListField.svelte';
  import Icon from '../components/Icon.svelte';

  let { kind } = $props();
  const { info, operation } = project;
  const { busy: agentBusy } = chat;
  const trainer = $derived(kind === 'trainers');
  const label = $derived($t(trainer ? 'Trainers' : 'Scripts'));
  const idOf = (entry) => entry?.id ?? entry?.label;
  const template = (id) => `script ${id || 'TaurosScene'} {\n    end\n}\n`;

  let data = $state.raw(null);
  let expected = $state.raw(null);
  let draft = $state(null);
  let flags = $state([]);
  let query = $state(get(storySelection) ?? '');
  let revision = $state(0);
  let selectedSymbol = $state('');
  let loading = $state(false);
  let saving = $state(false);
  let loadError = $state('');
  let saveError = $state('');
  let status = $state('');
  let looking = $state(false);
  let references = $state.raw(null);
  let referenceError = $state('');
  let discardDialog;
  let discardAction = null;
  let loadRequest = 0;
  let referenceRequest = 0;

  const dirty = $derived(!!draft && (JSON.stringify(draft) !== JSON.stringify(expected) || flags.length > 0));
  const blocked = $derived(loading || saving || !!$operation || $agentBusy);
  const stale = $derived(!!expected && !!data && JSON.stringify(expected) !== JSON.stringify(
    data.records.find((record) => idOf(record) === idOf(expected)),
  ));
  const valid = $derived(trainer
    ? /^TRAINER_[A-Za-z0-9_]+$/.test(draft?.id ?? '') && !!draft.name.trim()
      && draft.party.members.length > 0 && draft.party.members.every((member) => member.species.trim()
        && Number.isInteger(member.level) && member.level >= 1 && member.level <= 100)
    : /^[A-Za-z_][A-Za-z0-9_]*$/.test(draft?.label ?? '') && !!draft.source.trim());
  const projectPath = $derived($info?.path);
  const shown = $derived((data?.records ?? []).filter((entry) => {
    const term = query.trim().toLowerCase();
    return [idOf(entry), entry.name, entry.map].some((value) => value?.toLowerCase().includes(term));
  }));

  function clearReferences() {
    referenceRequest += 1;
    looking = false;
    references = null;
    referenceError = '';
  }

  function show(entry, original = entry) {
    expected = original;
    draft = entry ? structuredClone(entry) : null;
    flags = [];
    selectedSymbol = '';
    clearReferences();
    status = '';
    saveError = '';
    revision += 1;
  }

  async function load({ keepDraft = false } = {}) {
    const request = ++loadRequest;
    loading = true;
    loadError = '';
    try {
      const result = await ipc.invoke('story_data', { kind });
      if (request !== loadRequest) return false;
      data = result;
      const requested = get(storySelection);
      if (requested || (!keepDraft && draft)) {
        const updated = result.records.find((entry) => idOf(entry) === (requested ?? idOf(draft)));
        show(updated ?? null);
        storySelection.set(null);
      }
      return true;
    } catch (error) {
      if (request === loadRequest) loadError = String(error);
      return false;
    } finally {
      if (request === loadRequest) loading = false;
    }
  }

  $effect(() => {
    void $storyRefresh;
    if (projectPath) untrack(() => load({ keepDraft: dirty }));
  });

  function protectDraft(action) {
    if (saving) return;
    if (!dirty) { action(); return; }
    discardAction = action;
    if (!discardDialog.open) discardDialog.showModal();
  }
  leaveView.set(protectDraft);

  function closeDiscard(confirmed) {
    const action = discardAction;
    discardAction = null;
    discardDialog.close();
    if (confirmed) action?.();
  }

  onDestroy(() => {
    loadRequest += 1;
    clearReferences();
    leaveView.update((guard) => guard === protectDraft ? null : guard);
    viewActions.set([]);
    viewContext.update((current) => current?.view === kind ? null : current);
  });

  function confirmUnload(event) {
    if (dirty || saving) {
      event.preventDefault();
      event.returnValue = '';
    }
  }

  function choose(entry) {
    if (entry !== expected) protectDraft(() => show(entry));
  }

  function create() {
    protectDraft(() => {
      const entity = trainer
        ? { id: '', name: '', class: null, items: [], double_battle: false, ai_flags: [], party: {
          members: [{ species: '', level: 5, held_item: null, moves: [], nickname: null, ability: null, extensions: {} }],
        }, extensions: {} }
        : { label: '', map: null, language: 'poryscript', source: template('') };
      show(entity, null);
    });
  }

  function changeLabel(value) {
    if (draft.source === template(draft.label)) {
      draft.source = template(value);
      revision += 1;
    }
    draft.label = value;
  }

  function reload() {
    protectDraft(() => load());
  }

  async function save() {
    if (blocked || !dirty || !valid || stale) return;
    const entry = $state.snapshot(draft);
    const edit = { kind, expected, draft: entry };
    if (!trainer) edit.allocate_flags = $state.snapshot(flags);
    saving = true;
    saveError = '';
    status = '';
    try {
      const result = await ipc.invoke('story_save', { edit });
      // Resolve the freshly parsed representation (the connector may supply defaults).
      // A successful write stays acknowledged even if this follow-up read fails.
      expected = entry;
      flags = [];
      const loaded = await load();
      if (!loaded) data = null;
      status = $t(result.commit ? (trainer ? 'Trainer saved.' : 'Scene compiled and saved.') : 'No file changes.');
    } catch (error) {
      saveError = String(error);
    } finally {
      saving = false;
    }
  }

  async function findReferences() {
    const selected = selectedSymbol.trim();
    const symbol = /^[A-Za-z_][A-Za-z0-9_]*$/.test(selected) ? selected : idOf(draft);
    if (!symbol) return;
    const request = ++referenceRequest;
    looking = true;
    referenceError = '';
    references = null;
    try {
      const matches = await ipc.invoke('story_references', { symbol });
      if (request === referenceRequest) references = { symbol, matches };
    } catch (error) {
      if (request === referenceRequest) referenceError = String(error);
    } finally {
      if (request === referenceRequest) looking = false;
    }
  }

  function openMap(map, eventIndex = null) {
    navigate('maps', null, async () => {
      await tick();
      if (await maps.open(map) && eventIndex != null) maps.selectEvent(eventIndex);
    });
  }

  $effect(() => {
    viewActions.set([
      { id: 'story-reload', label: $t('Reload'), disabled: !$info || blocked, run: reload, collapse: 2 },
      { id: 'story-new', label: $t(trainer ? 'New trainer' : 'New scene'), icon: 'plus', disabled: !data || blocked, run: create, collapse: 1 },
      { id: 'story-save', label: $t(trainer ? 'Save trainer' : 'Compile & save'), icon: 'save',
        primary: true, busy: saving, disabled: blocked || !data || !dirty || !valid || stale, run: save },
    ]);
  });

  $effect(() => {
    const id = idOf(draft);
    const items = draft ? [
      { key: trainer ? 'trainer' : 'scene', value: id },
      { key: trainer ? 'name' : 'map', value: trainer ? draft.name : draft.map },
      ...(trainer ? [{ key: 'party', value: draft.party.members.map(({ species, level }) => ({ species, level })) }] : []),
      { key: 'unsaved', value: dirty },
    ] : [];
    viewContext.set({
      view: kind,
      status: draft ? (dirty || loading || stale ? 'stale' : 'current') : 'unavailable',
      reason: stale ? 'entry changed on disk' : dirty ? 'form has unsaved changes' : loading ? 'loading project data' : null,
      summary: id ? `${label} · ${id}` : label,
      items,
    });
  });
</script>

<svelte:window onbeforeunload={confirmUnload} />

<dialog bind:this={discardDialog} aria-labelledby="discard-title" class="card"
  onclose={() => { discardAction = null; }}>
  <h2 id="discard-title">{$t('Discard unsaved changes?')}</h2>
  <div class="discard-actions">
    <button type="button" onclick={() => closeDiscard(false)}>{$t('Cancel')}</button>
    <button type="button" class="danger" onclick={() => closeDiscard(true)}>{$t('Discard changes')}</button>
  </div>
</dialog>

{#if !$info}
  <div class="empty">{$t('Open a game project to edit trainers and scenes.')}</div>
{:else}
  <div class="story-layout">
    <aside class="catalog" aria-label={label}>
      <label class="field catalog-filter">
        {$t(trainer ? 'Find a trainer' : 'Find a scene')}
        <input type="search" bind:value={query} />
      </label>
      <ul class="entries">
        {#each shown as entry (idOf(entry))}
          <li><button type="button" class="ghost entry" aria-pressed={idOf(entry) === idOf(expected)}
            disabled={loading || saving} onclick={() => choose(entry)}>
            <span class:mono={!trainer}>{trainer ? entry.name || entry.id : entry.label}</span>
            {#if trainer && entry.name}<span class="mono muted">{entry.id}</span>
            {:else if entry.map}<span class="mono muted">{entry.map}</span>{/if}
          </button></li>
        {:else}
          {#if data}<li class="empty">{$t(query ? 'No matching entries.' : trainer ? 'No trainers in this project.' : 'No Poryscript scenes yet.')}</li>{/if}
        {/each}
      </ul>
    </aside>

    <div class="workspace">
      {#if loading}<p class="muted" role="status">{$t('Loading project data…')}</p>{/if}
      {#if loadError}<pre class="diagnostic" role="alert">{loadError}</pre>{/if}
      {#if saveError}<pre class="diagnostic" role="alert">{saveError}</pre>{/if}
      {#if stale}<p class="diagnostic" role="alert">{$t('This entry changed on disk. Reload it before saving.')}</p>{/if}
      {#if status}<p class="saved" role="status">{status}</p>{/if}
      {#if draft}
        <header class="record-heading">
          <h2>{trainer ? draft.name || $t('New trainer') : draft.label || $t('New scene')}</h2>
          {#if dirty}<span class="muted small">{$t('Unsaved changes')}</span>{/if}
        </header>
        {#if trainer}
          {#key revision}<TrainerForm bind:draft existing={!!expected} species={data?.species ?? []} disabled={blocked} />{/key}
        {:else}
          <fieldset disabled={blocked} class="scene-fields">
            <label class="field">{$t('Scene label')}
              <input class="mono" value={draft.label} readonly={!!expected} placeholder="TaurosScene"
                oninput={(event) => changeLabel(event.currentTarget.value)} />
            </label>
            <label class="field">{$t('Map')}
              <select value={draft.map ?? ''} disabled={!!expected} onchange={(event) => { draft.map = event.currentTarget.value || null; }}>
                <option value="">{$t('Shared scene')}</option>
                {#each $info.map_bounds as map (map.id)}
                  <option value={map.id}>{map.name || map.id}</option>
                {/each}
              </select>
            </label>
            <IdListField label={$t('Allocate flags on save')} values={flags} placeholder="FLAG_TAUROS_SCENE_SEEN"
              update={(values) => { flags = values; }} />
          </fieldset>
          {#key revision}
            <PoryEditor source={draft.source} disabled={blocked} label={$t('Poryscript source')}
              update={(source) => { draft.source = source; }} select={(symbol) => { selectedSymbol = symbol; }} />
          {/key}
        {/if}

        <div class="record-tools">
          {#if !trainer && draft.map}
            <button type="button" disabled={saving} onclick={() => openMap(draft.map)}>
              <Icon name="map" />{$t('Open map')}
            </button>
          {/if}
          {#if !trainer && /^TRAINER_[A-Za-z0-9_]+$/.test(selectedSymbol)}
            <button type="button" disabled={saving} onclick={() => navigate('trainers', selectedSymbol)}>{$t('Open trainer')}</button>
          {/if}
          <button type="button" disabled={blocked || looking || !idOf(draft)} onclick={findReferences}>
            {$t('Find references')}
          </button>
        </div>
        {#if referenceError}<pre class="diagnostic" role="alert">{referenceError}</pre>{/if}
        {#if looking}<p class="muted" role="status">{$t('Finding references…')}</p>{/if}
        {#if references}
          <section class="references">
            <h3>{$t('References to {symbol}', { symbol: references.symbol })}</h3>
            {#if references.matches.length}
              <ul>
                {#each references.matches as match}
                  <li>
                    {#if match.scene}
                      <button type="button" class="ghost mono" onclick={() => {
                        if (trainer) navigate('scripts', match.label);
                        else {
                          const entry = data?.records.find((record) => record.label === match.label);
                          if (entry) choose(entry);
                        }
                      }}>{match.label}</button>
                    {:else}<code>{match.label}</code>{/if}
                    {#if match.map}<button type="button" class="ghost mono" onclick={() => openMap(match.map, match.event_index)}>{match.map}</button>{/if}
                  </li>
                {/each}
              </ul>
            {:else}<p class="muted">{$t('No references found in modelled scenes or map events.')}</p>{/if}
          </section>
        {/if}
      {:else if data}
        <div class="empty">{$t(trainer ? 'Choose a trainer or create one.' : 'Choose a scene or create one.')}</div>
      {/if}
    </div>
  </div>
{/if}

<style>
  dialog { width: min(390px, calc(100vw - 32px)); padding: 16px; color: var(--text); box-shadow: var(--shadow); }
  dialog::backdrop { background: rgb(0 0 0 / 45%); }
  .discard-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
  .story-layout { display: grid; grid-template-columns: minmax(155px, 235px) minmax(0, 1fr); flex: 1; min-height: 0;  }
  .catalog { background: var(--surface-2); border-right: 1px solid var(--border); min-height: 0; min-width: 0; display: flex; flex-direction: column; }
  .catalog-filter { padding: 10px 12px; }
  .entries, .references ul { list-style: none; padding: 0; margin: 0; }
  .entries { overflow: auto; padding: 0 6px 6px; }
  .entry { display: grid; justify-content: stretch; justify-items: start; width: 100%; gap: 1px; min-height: 36px; text-align: left; padding-block: 4px; white-space: normal; overflow-wrap: anywhere; }
  .workspace { min-height: 0; overflow: auto; padding: 14px 16px; }
  .record-heading { display: flex; align-items: baseline; flex-wrap: wrap; gap: 6px 14px; margin-bottom: 12px; overflow-wrap: anywhere; }
  .record-heading h2 { font-size: 17px; }
  .workspace > p, .workspace > pre { margin: 0 0 10px; }
  .diagnostic { padding: 8px 10px; background: var(--err-soft); color: var(--err); border-radius: var(--radius-sm); white-space: pre-wrap; overflow-wrap: anywhere; }
  .saved { color: var(--ok); }
  .scene-fields { border: 0; margin: 0 0 12px; padding: 0; min-width: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 174px), 1fr)); gap: 8px; }
  .record-tools { display: flex; flex-wrap: wrap; gap: 7px; margin-top: 12px; }
  .references { border-top: 1px solid var(--border); margin-top: 12px; padding-top: 8px; }
  .references li { display: flex; align-items: baseline; flex-wrap: wrap; gap: 4px 8px; overflow-wrap: anywhere; }
  .references button { white-space: normal; overflow-wrap: anywhere; max-width: 100%; }
  @media (max-width: 680px) {
    .story-layout { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
    .catalog { border-right: 0; border-bottom: 1px solid var(--border); max-height: 155px; }
  }
</style>
