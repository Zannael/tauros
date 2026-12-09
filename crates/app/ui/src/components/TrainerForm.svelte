<script>
  import IdListField from './IdListField.svelte';
  import { t } from '../lib/i18n.js';
  let { draft = $bindable(), existing, species, disabled } = $props();
  const memberFields = ['Gender', 'Nature', 'IVs', 'EVs'];
  const trainerFields = ['Pic', 'Gender', 'Music'];

  function extension(record, field, value) {
    if (value) record.extensions[field] = value;
    else delete record.extensions[field];
  }

  function addMember() {
    draft.party.members.push({
      species: '', level: 5, held_item: null, moves: [], nickname: null, ability: null, extensions: {},
    });
  }
</script>

<fieldset {disabled}>
  <div class="fields">
    <label class="field">{$t('Trainer ID')}
      <input class="mono" placeholder="TRAINER_" bind:value={draft.id} readonly={existing} />
    </label>
    <label class="field">{$t('Name')}<input bind:value={draft.name} /></label>
    <label class="field">{$t('Trainer class')}
      <input value={draft.class ?? ''} oninput={(event) => { draft.class = event.currentTarget.value || null; }} />
    </label>
    {#each trainerFields as field (field)}
      <label class="field">{$t(field)}
        <input value={draft.extensions[field] ?? ''} oninput={(event) => extension(draft, field, event.currentTarget.value)} />
      </label>
    {/each}
    <IdListField label={$t('Bag items')} values={draft.items} placeholder="ITEM_POTION" update={(items) => { draft.items = items; }} />
    <IdListField label={$t('AI flags')} values={draft.ai_flags} placeholder="AI_FLAG_CHECK_BAD_MOVE" update={(flags) => { draft.ai_flags = flags; }} />
    <label class="check"><input type="checkbox" bind:checked={draft.double_battle} /> {$t('Double battle')}</label>
  </div>

  <div class="party-heading">
    <h3>{$t('Party')} <span class="muted small">{draft.party.members.length}/6</span></h3>
    <button type="button" disabled={draft.party.members.length >= 6} onclick={addMember}>{$t('Add Pokémon')}</button>
  </div>
  <datalist id="trainer-species">
    {#each species as option (option.id)}
      <option value={option.id} label={option.name}></option>
    {/each}
  </datalist>
  {#each draft.party.members as member, index (member)}
    <section class="party-member">
      <div class="slot-head">
        <h4>{index + 1}. {member.nickname || member.species || $t('Pokémon')}</h4>
        <button type="button" class="ghost" aria-label={$t('Remove party member {number}', { number: index + 1 })}
          onclick={() => draft.party.members.splice(index, 1)}>{$t('Remove')}</button>
      </div>
      <div class="fields">
        <label class="field">{$t('Species')}<input class="mono" bind:value={member.species} list="trainer-species" placeholder="SPECIES_" /></label>
        <label class="field">{$t('Level')}<input type="number" min="1" max="100" step="1" bind:value={member.level} /></label>
        {#each [['Nickname', 'nickname', ''], ['Held item', 'held_item', 'ITEM_'], ['Ability', 'ability', 'ABILITY_']] as [label, key, placeholder] (key)}
          <label class="field">{$t(label)}
            <input class:mono={!!placeholder} {placeholder} value={member[key] ?? ''}
              oninput={(event) => { member[key] = event.currentTarget.value || null; }} />
          </label>
        {/each}
        <IdListField label={$t('Moves')} values={member.moves} placeholder="MOVE_TACKLE, MOVE_GROWL"
          update={(moves) => { member.moves = moves; }} />
        {#each memberFields as field (field)}
          <label class="field">{$t(field)}
            <input value={member.extensions[field] ?? ''} placeholder={field === 'IVs' || field === 'EVs' ? '0 HP / 0 Atk' : ''}
              oninput={(event) => extension(member, field, event.currentTarget.value)} />
          </label>
        {/each}
      </div>
    </section>
  {/each}
</fieldset>

<style>
  fieldset { border: 0; padding: 0; margin: 0; min-width: 0; }
  .fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 185px), 1fr)); gap: 12px; }
  .check { display: flex; align-items: center; gap: 6px; min-height: 34px; }
  .party-heading, .slot-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .party-heading { margin-top: 20px; margin-bottom: 4px; }
  .party-member { border-top: 1px solid var(--border); padding-block: 10px 14px; }
  .slot-head { margin-bottom: 8px; }
  h3, h4 { margin: 0; overflow-wrap: anywhere; }
</style>
