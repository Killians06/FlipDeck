<script lang="ts">
  let { checked = $bindable(false), onchange }: { checked?: boolean; onchange?: (v: boolean) => void } = $props();
</script>

<button
  role="switch"
  aria-checked={checked}
  aria-label="Activer"
  class="relative h-[22px] w-[38px] shrink-0 rounded-full transition {checked ? 'bg-accent shadow-[0_0_12px_-2px_rgb(124_92_255)]' : 'bg-ink-600'}"
  onclick={() => { checked = !checked; onchange?.(checked); }}
>
  <span class="absolute top-[3px] left-[3px] size-4 rounded-full bg-white shadow transition-transform {checked ? 'translate-x-4' : ''}"></span>
</button>
