<script lang="ts">
  import { app } from "./store.svelte";
  import Search from "@lucide/svelte/icons/search";
  import ArrowDown from "@lucide/svelte/icons/arrow-down-to-line";
  import { tick } from "svelte";

  let level = $state<"all" | "warn">("all");
  let query = $state("");
  let follow = $state(true);
  let box: HTMLDivElement | undefined = $state();

  const rows = $derived(
    app.logs.filter((l) => (level === "all" || l.level === "WARN" || l.level === "ERROR") && (!query || l.message.toLowerCase().includes(query.toLowerCase()))),
  );

  $effect(() => {
    void rows.length;
    if (follow && box) tick().then(() => box && (box.scrollTop = box.scrollHeight));
  });

  const color: Record<string, string> = { ERROR: "text-bad", WARN: "text-warn", INFO: "text-ink-300", DEBUG: "text-ink-500" };
</script>

<div class="flex min-w-0 flex-1 flex-col p-8">
  <div class="mb-4 flex items-end gap-3">
    <div class="flex-1">
      <h1 class="text-[22px] font-semibold tracking-tight">Journal</h1>
      <p class="mt-1 text-[13px] text-ink-400">Lance FlipDeck avec <span class="font-mono text-ink-300">--debug</span> pour voir les masques bruts des boutons.</p>
    </div>
    <div class="relative w-64">
      <Search size={14} class="absolute top-1/2 left-3 -translate-y-1/2 text-ink-400" />
      <input class="input pl-9" placeholder="Filtrer…" bind:value={query} />
    </div>
    <div class="seg w-48">
      <button aria-pressed={level === "all"} onclick={() => (level = "all")}>Tout</button>
      <button aria-pressed={level === "warn"} onclick={() => (level = "warn")}>Alertes</button>
    </div>
    <button class="btn btn-icon {follow ? '!text-accent-soft' : ''}" title="Suivre" onclick={() => (follow = !follow)}><ArrowDown size={15} /></button>
  </div>

  <div bind:this={box} class="panel flex-1 overflow-y-auto !rounded-xl !bg-ink-950 p-3 font-mono text-[12px] leading-[1.7]" onwheel={() => (follow = false)}>
    {#each rows as l}
      <div class="flex gap-3 rounded px-2 hover:bg-white/[0.025]">
        <span class="shrink-0 text-ink-500 tabular-nums">{l.time}</span>
        <span class="w-11 shrink-0 font-semibold {color[l.level] ?? 'text-ink-300'}">{l.level}</span>
        <span class="min-w-0 break-words text-ink-200 select-text">{l.message}</span>
      </div>
    {:else}
      <div class="py-10 text-center text-ink-500">Rien à afficher</div>
    {/each}
  </div>
</div>
