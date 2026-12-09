<script>
  import { untrack } from 'svelte';
  let { label, values, placeholder = '', update } = $props();
  const parse = (value) => value.split(',').map((part) => part.trim()).filter(Boolean);
  let text = $state(untrack(() => values.join(', ')));
  $effect(() => {
    if (JSON.stringify(values) !== JSON.stringify(parse(text))) text = values.join(', ');
  });
</script>

<label class="field">
  {label}
  <input class="mono" {placeholder} value={text} oninput={(event) => {
    text = event.currentTarget.value;
    update(parse(text));
  }} />
</label>
