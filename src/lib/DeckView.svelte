<script lang="ts">
  import { app } from "./store.svelte";
  import { api } from "./api";
  import Device from "./Device.svelte";
  import Inspector from "./Inspector.svelte";
  import MonitorUp from "@lucide/svelte/icons/monitor-up";
  import Copy from "@lucide/svelte/icons/copy";
  import Trash from "@lucide/svelte/icons/trash";
  import Layers from "@lucide/svelte/icons/layers";
  import Headphones from "@lucide/svelte/icons/headphones";
  import Speaker from "@lucide/svelte/icons/speaker";

  let stageW = $state(800);
  let stageH = $state(600);
  // L'appareil occupe la place disponible (largeur et hauteur).
  const scale = $derived(Math.max(1.15, Math.min(2.2, (stageW - 230) / 320, (stageH - 210) / 240)));

  const page = $derived(app.page);
  const live = $derived(app.livePages.has(app.pageIndex));
  const panels = $derived(app.deck && app.isConnected(app.deck.id) ? 1 : 0);
  let confirmDelete = $state(false);

  async function showOnFip() {
    if (app.deck) await api.showPage(app.deck.id, app.pageIndex);
    app.toast("ok", "Page affichée sur le FIP");
  }
</script>

<div class="flex min-w-0 flex-1">
  <section class="flex min-w-0 flex-1 flex-col">
    {#if page}
      <div class="flex items-center gap-3 border-b border-white/5 px-6 py-3.5">
        <input
          class="min-w-0 flex-1 rounded-lg border border-transparent bg-transparent px-2 py-1 -ml-2 text-[19px] font-semibold tracking-tight transition hover:border-white/8 focus:border-accent/50 focus:bg-ink-900 focus:outline-none"
          bind:value={page.name}
          placeholder="Nom de la page"
          maxlength="32"
        />
        <div class="seg w-[290px]">
          <button aria-pressed={page.type === "buttons"} onclick={() => (page.type = "buttons")} class="flex items-center justify-center gap-1.5"><Layers size={13} /> Boutons</button>
          <button aria-pressed={page.type === "discord"} onclick={() => (page.type = "discord")} class="flex items-center justify-center gap-1.5"><Headphones size={13} /> Discord</button>
          <button aria-pressed={page.type === "audio"} onclick={() => (page.type = "audio")} class="flex items-center justify-center gap-1.5"><Speaker size={13} /> Son</button>
        </div>
        <div class="h-6 w-px bg-white/8"></div>
        <button class="btn" disabled={panels === 0 || live} onclick={showOnFip} title={panels === 0 ? "Aucun FIP branché" : "Afficher cette page sur le FIP"}>
          <MonitorUp size={15} />
          {live ? "Sur le FIP" : "Afficher sur le FIP"}
        </button>
        <button class="btn btn-icon" title="Dupliquer la page" onclick={() => app.duplicatePage(app.pageIndex)}><Copy size={15} /></button>
        <div class="relative">
          <button class="btn btn-icon btn-danger" title="Supprimer la page" disabled={(app.deck?.pages.length ?? 0) <= 1} onclick={() => (confirmDelete = true)}><Trash size={15} /></button>
          {#if confirmDelete}
            <button class="fixed inset-0 z-10 cursor-default" aria-label="Annuler" onclick={() => (confirmDelete = false)}></button>
            <div class="panel animate-pop absolute top-10 right-0 z-20 w-64 !bg-ink-800 p-4">
              <div class="text-[13px] font-semibold">Supprimer « {page.name} » ?</div>
              <p class="mt-1 text-[12px] text-ink-400">Ses 6 boutons seront perdus.</p>
              <div class="mt-3 flex justify-end gap-2">
                <button class="btn" onclick={() => (confirmDelete = false)}>Annuler</button>
                <button class="btn !bg-bad/90 !text-white hover:!bg-bad" onclick={() => { app.deletePage(app.pageIndex); confirmDelete = false; }}>Supprimer</button>
              </div>
            </div>
          {/if}
        </div>
      </div>
    {/if}

    <div
      class="relative grid flex-1 place-items-center overflow-hidden"
      bind:clientWidth={stageW}
      bind:clientHeight={stageH}
      style="background:
        radial-gradient(60% 55% at 50% 45%, rgb(124 92 255 / 0.10), transparent 70%),
        radial-gradient(circle at 1px 1px, rgb(255 255 255 / 0.045) 1px, transparent 0) 0 0 / 22px 22px;"
    >
      <div class="animate-fade-in">
        <Device {scale} />
      </div>
      <div class="absolute bottom-4 left-1/2 -translate-x-1/2 whitespace-nowrap text-[11.5px] text-ink-500">
        Molette gauche : clic ou molette de la souris pour feuilleter les pages
      </div>
    </div>
  </section>

  <Inspector />
</div>
