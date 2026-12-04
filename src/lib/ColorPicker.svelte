<script lang="ts">
  import { ACCENTS } from "./store.svelte";
  import Check from "@lucide/svelte/icons/check";

  let { value = $bindable(), fallback = "#7C5CFF", allowAuto = true }: { value?: string; fallback?: string; allowAuto?: boolean } = $props();
  const current = $derived((value ?? "").toUpperCase());
</script>

<div class="flex flex-wrap items-center gap-1.5">
  {#if allowAuto}
    <button
      class="grid size-7 place-items-center rounded-full border text-[9px] font-bold transition {!value ? 'border-white/60 text-ink-100' : 'border-white/10 text-ink-400 hover:border-white/30'}"
      style="background: repeating-linear-gradient(45deg, #1c1c25 0 4px, #24242f 4px 8px);"
      title="Couleur par défaut"
      onclick={() => (value = undefined)}>AUTO</button
    >
  {/if}
  {#each ACCENTS as c}
    <button
      class="relative grid size-7 place-items-center rounded-full transition hover:scale-110"
      style="background: {c}; box-shadow: {current === c ? `0 0 0 2px #0d0d13, 0 0 0 4px ${c}` : 'inset 0 0 0 1px rgb(255 255 255 / 0.15)'};"
      title={c}
      onclick={() => (value = c)}
    >
      {#if current === c}<Check size={13} strokeWidth={3} class="text-white drop-shadow" />{/if}
    </button>
  {/each}
  <label class="relative grid size-7 cursor-pointer place-items-center overflow-hidden rounded-full border border-white/15" title="Couleur personnalisée"
    style="background: conic-gradient(#f87171, #fbbf24, #34d399, #38bdf8, #a78bfa, #f472b6, #f87171);">
    <input type="color" class="absolute inset-0 cursor-pointer opacity-0" value={value ?? fallback} oninput={(e) => (value = (e.currentTarget as HTMLInputElement).value.toUpperCase())} />
  </label>
  {#if value && !ACCENTS.includes(current)}
    <span class="ml-1 font-mono text-[11.5px] text-ink-300">{current}</span>
  {/if}
</div>
