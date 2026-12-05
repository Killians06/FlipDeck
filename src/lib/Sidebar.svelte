<script lang="ts">
  import { app, type View } from "./store.svelte";
  import LayoutGrid from "@lucide/svelte/icons/layout-grid";
  import Headphones from "@lucide/svelte/icons/headphones";
  import Settings from "@lucide/svelte/icons/settings";
  import ScrollText from "@lucide/svelte/icons/scroll-text";
  import Plus from "@lucide/svelte/icons/plus";
  import Layers from "@lucide/svelte/icons/layers";
  import GripVertical from "@lucide/svelte/icons/grip-vertical";
  import DeckList from "./DeckList.svelte";
  import Activity from "@lucide/svelte/icons/activity";
  import Speaker from "@lucide/svelte/icons/speaker";
  import { SYSTEM_PAGE_METRICS } from "./metrics";

  const nav: { id: View; label: string; icon: typeof LayoutGrid }[] = [
    { id: "deck", label: "Deck", icon: LayoutGrid },
    { id: "discord", label: "Discord", icon: Headphones },
    { id: "settings", label: "Réglages", icon: Settings },
    { id: "logs", label: "Journal", icon: ScrollText },
  ];

  let dragFrom = $state<number | null>(null);
  let dragOver = $state<number | null>(null);
  let addOpen = $state(false);

  function drop(i: number) {
    if (dragFrom !== null) app.movePage(dragFrom, i);
    dragFrom = dragOver = null;
  }
</script>

<aside class="flex w-[236px] shrink-0 flex-col border-r border-white/5 bg-ink-900/60">
  <nav class="flex flex-col gap-0.5 p-3">
    {#each nav as n (n.id)}
      {@const Icon = n.icon}
      <button
        class="group relative flex h-9 items-center gap-3 rounded-[9px] px-3 text-[13.5px] font-medium transition
          {app.view === n.id ? 'bg-white/[0.06] text-ink-100' : 'text-ink-400 hover:bg-white/[0.03] hover:text-ink-200'}"
        onclick={() => (app.view = n.id)}
      >
        {#if app.view === n.id}
          <span class="absolute top-2 bottom-2 left-0 w-[3px] rounded-full bg-accent shadow-[0_0_10px_rgb(124_92_255)]"></span>
        {/if}
        <Icon size={16} strokeWidth={1.9} />
        {n.label}
        {#if n.id === "discord" && app.discord?.status === "ready" && app.discord.channelName}
          <span class="ml-auto rounded-full bg-blurple/20 px-1.5 text-[10.5px] font-semibold text-[#aab2ff]">{app.discord.members.length}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="mx-4 h-px bg-white/5"></div>

  <DeckList />

  <div class="flex items-center justify-between px-5 pt-4 pb-2">
    <span class="min-w-0 truncate text-[11px] font-semibold tracking-[0.08em] text-ink-400 uppercase">
      Pages{(app.config?.decks.length ?? 0) > 1 ? ` · ${app.deck?.name ?? ""}` : ""}
    </span>
    <div class="relative">
      <button class="btn btn-ghost btn-icon !h-7 !w-7" title="Ajouter une page" onclick={() => (addOpen = !addOpen)}>
        <Plus size={15} />
      </button>
      {#if addOpen}
        <button class="fixed inset-0 z-10 cursor-default" aria-label="Fermer" onclick={() => (addOpen = false)}></button>
        <div class="panel animate-pop absolute top-8 right-0 z-20 w-52 !bg-ink-800 p-1.5">
          <button class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] hover:bg-white/5" onclick={() => { app.addPage("buttons"); app.view = "deck"; addOpen = false; }}>
            <Layers size={15} class="text-accent-soft" />
            <div><div class="font-medium">Page de boutons</div><div class="text-[11.5px] text-ink-400">6 actions programmables</div></div>
          </button>
          <button class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] hover:bg-white/5" onclick={() => { app.addPage("discord"); app.view = "deck"; addOpen = false; }}>
            <Headphones size={15} class="text-[#aab2ff]" />
            <div><div class="font-medium">Page Discord</div><div class="text-[11.5px] text-ink-400">Volume par personne</div></div>
          </button>
          <button class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] hover:bg-white/5" onclick={() => { app.addPage("audio"); app.view = "deck"; addOpen = false; }}>
            <Speaker size={15} class="text-[#7cc4ff]" />
            <div><div class="font-medium">Page son</div><div class="text-[11.5px] text-ink-400">Choisir la sortie audio</div></div>
          </button>
          <button class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] hover:bg-white/5" onclick={() => { app.addSystemPage(SYSTEM_PAGE_METRICS); app.view = "deck"; addOpen = false; }}>
            <Activity size={15} class="text-ok" />
            <div><div class="font-medium">Page système</div><div class="text-[11.5px] text-ink-400">CPU, RAM, GPU, VRAM…</div></div>
          </button>
        </div>
      {/if}
    </div>
  </div>

  <ol class="flex-1 space-y-0.5 overflow-y-auto px-3 pb-3">
    {#each app.deck?.pages ?? [] as p, i (p.id)}
      {@const active = app.view === "deck" && app.pageIndex === i}
      <li
        draggable="true"
        ondragstart={(e) => { dragFrom = i; e.dataTransfer?.setData("text/plain", String(i)); }}
        ondragover={(e) => { e.preventDefault(); dragOver = i; }}
        ondragleave={() => { if (dragOver === i) dragOver = null; }}
        ondrop={(e) => { e.preventDefault(); drop(i); }}
        ondragend={() => (dragFrom = dragOver = null)}
        class="group relative rounded-[10px] transition {dragOver === i && dragFrom !== i ? 'ring-1 ring-accent/60' : ''} {dragFrom === i ? 'opacity-40' : ''}"
      >
        <button
          class="flex h-10 w-full items-center gap-2.5 rounded-[10px] pr-2.5 pl-1.5 text-left text-[13px] transition
            {active ? 'bg-gradient-to-r from-accent/18 to-accent/5 text-ink-100 ring-1 ring-accent/25' : 'text-ink-300 hover:bg-white/[0.03] hover:text-ink-100'}"
          onclick={() => { app.pageIndex = i; app.view = "deck"; }}
        >
          <GripVertical size={14} class="shrink-0 cursor-grab text-ink-500 opacity-0 transition group-hover:opacity-100" />
          <span class="grid size-6 shrink-0 place-items-center rounded-md text-[11px] font-semibold {active ? 'bg-accent text-white' : 'bg-white/6 text-ink-300'}">{i + 1}</span>
          <span class="flex-1 truncate font-medium">{p.name || "Sans nom"}</span>
          {#if p.type === "discord"}
            <Headphones size={13} class="shrink-0 text-[#aab2ff]" />
          {/if}
          {#if app.livePages.has(i)}
            <span class="dot bg-ok shadow-[0_0_8px_rgb(52_211_153)]" title="Affichée sur le FIP"></span>
          {/if}
        </button>
      </li>
    {/each}
  </ol>

  <div class="border-t border-white/5 px-5 py-3 text-[11px] text-ink-500">
    Glisse les pages pour les réordonner
  </div>
</aside>
