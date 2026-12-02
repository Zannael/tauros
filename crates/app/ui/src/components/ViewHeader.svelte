<script>
  // The active view's title and the actions it declares: buttons in order, custom
  // controls rendered by the view, and an overflow menu for the rest. When the
  // header is too narrow for one row, actions with a `collapse` rank move into the
  // overflow menu, lowest rank first (a control moves as its `commands`).
  import { tick } from 'svelte';
  import Icon from './Icon.svelte';
  import Popover from './Popover.svelte';
  import MenuItem from './MenuItem.svelte';
  import { viewActions } from '../lib/app.js';
  import { t } from '../lib/i18n.js';
  let { title } = $props();
  let header, heading, actionsEl;
  let collapsed = $state(0);

  const ranked = $derived($viewActions.filter((a) => a.collapse != null && !a.overflow).sort((a, b) => a.collapse - b.collapse));
  const hidden = $derived(new Set(ranked.slice(0, collapsed).map((a) => a.id)));
  const visible = $derived($viewActions.filter((a) => !a.overflow && !hidden.has(a.id)));
  // A control's commands form a group; plain buttons moved together share one.
  const moved = $derived($viewActions.filter((a) => hidden.has(a.id)).flatMap((a, i, all) =>
    (a.snippet ? a.commands || [] : [a]).map((c, j) => ({ ...c, id: `${a.id}:${c.id}`, checked: c.checked ?? c.pressed,
      separator: j === 0 && i > 0 && !!(a.snippet || all[i - 1].snippet) }))));
  const overflow = $derived([...moved, ...$viewActions.filter((a) => a.overflow).map((a, i) => (i === 0 && moved.length ? { ...a, separator: true } : a))]);

  // One row: the actions sit beside the title and no higher than a button.
  const wraps = () => !!actionsEl && (actionsEl.offsetTop > heading.offsetTop + 4 || actionsEl.offsetHeight > 40);
  // A newer fit (another view, another width) takes over from one still running.
  let generation = 0;
  async function fit() {
    if (!header) return;
    const mine = ++generation;
    collapsed = 0;
    await tick();
    while (mine === generation && wraps() && collapsed < ranked.length) { collapsed++; await tick(); }
  }
  // Again when the header is resized or the view declares other actions.
  const ids = $derived($viewActions.map((a) => a.id).join(','));
  $effect(() => { ids; fit(); });
  $effect(() => {
    if (!header) return;
    let width = header.clientWidth;
    const observer = new ResizeObserver(() => { if (header.clientWidth !== width) { width = header.clientWidth; fit(); } });
    observer.observe(header);
    return () => observer.disconnect();
  });
</script>

<header class="view-header" bind:this={header}>
  <h1 bind:this={heading}>{title}</h1>
  <div class="actions" bind:this={actionsEl}>
    {#each visible as action (action.id)}
      {#if action.snippet}
        {@render action.snippet()}
      {:else}
        <button type="button" class:primary={action.primary} class:icon={action.iconOnly}
          disabled={action.disabled} aria-pressed={action.pressed === undefined ? undefined : String(action.pressed)}
          title={action.title || action.label} aria-label={action.label} onclick={action.run}>
          {#if action.busy}<span class="spin"></span>{:else if action.icon}<Icon name={action.icon} />{/if}
          {#if !action.iconOnly}<span>{action.label}</span>{/if}
        </button>
      {/if}
    {/each}
    {#if overflow.length}
      <Popover icon="more" label="" title={$t('More actions')}>
        {#snippet children({ close })}
          {#each overflow as action (action.id)}
            {#if action.separator}<hr />{/if}
            <MenuItem label={action.label} icon={action.icon} disabled={action.disabled} checked={action.checked}
              title={action.title} hint={action.hint} onclick={() => { close(); action.run(); }} />
          {/each}
        {/snippet}
      </Popover>
    {/if}
  </div>
</header>

<style>
  .view-header { display: flex; align-items: center; gap: 12px; padding: 10px 16px; border-bottom: 1px solid var(--border);
    background: var(--surface); min-height: 52px; flex-wrap: wrap; }
  h1 { flex: 1; min-width: 120px; }
  .actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
  hr { border: 0; border-top: 1px solid var(--border); margin: 4px 2px; width: 100%; }
</style>
