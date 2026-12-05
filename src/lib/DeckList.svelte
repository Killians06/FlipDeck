<script lang="ts">
  // Liste des FIP (un deck par FIP) : choix du deck édité, nom, association au FIP physique.
  import { app } from "./store.svelte";
  import { api } from "./api";
  import Plus from "@lucide/svelte/icons/plus";
  import Settings2 from "@lucide/svelte/icons/settings-2";
  import ScanEye from "@lucide/svelte/icons/scan-eye";
  import Trash from "@lucide/svelte/icons/trash";
  import Gauge from "@lucide/svelte/icons/gauge";

  let editing = $state<number | null>(null);

  const decks = $derived(app.config?.decks ?? []);
  const panels = $derived(app.status?.engine.panels ?? []);

  /** FIP proposés pour un deck : ceux branchés, plus celui qui lui est déjà associé. */
  function serialChoices(i: number) {
    const list = panels.map((p) => p.serial);
    const own = decks[i]?.serial;
    if (own && !list.includes(own)) list.push(own);
    return list;
  }

  function serialLabel(serial: string) {
    const owner = decks.find((d) => d.serial === serial);
    const plugged = panels.some((p) => p.serial === serial);
    return `${serial}${plugged ? "" : " (débranché)"}${owner ? ` · ${owner.name}` : ""}`;
  }
</script>

<div class="flex items-center justify-between px-5 pt-4 pb-2">
  <span class="text-[11px] font-semibold tracking-[0.08em] text-ink-400 uppercase">FIP</span>
  <button class="btn btn-ghost btn-icon !h-7 !w-7" title="Ajouter un FIP" onclick={() => { app.addDeck(); app.view = "deck"; }}>
    <Plus size={15} />
  </button>
</div>

<ul class="space-y-0.5 px-3">
  {#each decks as d, i (d.id)}
    {@const active = app.deckIndex === i}
    {@const online = app.isConnected(d.id)}
    <li class="group relative">
      <button
        class="flex h-10 w-full items-center gap-2.5 rounded-[10px] pr-9 pl-2.5 text-left text-[13px] transition
          {active ? 'bg-white/[0.06] text-ink-100 ring-1 ring-white/8' : 'text-ink-300 hover:bg-white/[0.03] hover:text-ink-100'}"
        onclick={() => { app.selectDeck(i); app.view = "deck"; }}
      >
        <span class="relative grid size-6 shrink-0 place-items-center rounded-md {active ? 'bg-accent/20 text-accent-soft' : 'bg-white/6 text-ink-400'}">
          <Gauge size={14} />
          <span
            class="absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full border-2 border-ink-900 {online ? 'bg-ok' : 'bg-ink-500'}"
            title={online ? "FIP branché" : d.serial ? "FIP débranché" : "Aucun FIP associé"}
          ></span>
        </span>
        <span class="min-w-0 flex-1">
          <span class="block truncate font-medium">{d.name}</span>
          <span class="block truncate text-[10.5px] text-ink-500">{d.pages.length} page{d.pages.length > 1 ? "s" : ""}{online ? " · branché" : d.serial ? "" : " · non associé"}</span>
        </span>
      </button>
      <button
        class="absolute top-1/2 right-1.5 grid size-7 -translate-y-1/2 place-items-center rounded-md text-ink-400 opacity-0 transition group-hover:opacity-100 hover:bg-white/8 hover:text-ink-100 {editing === i ? 'opacity-100' : ''}"
        title="Réglages de ce FIP"
        onclick={() => (editing = editing === i ? null : i)}
      >
        <Settings2 size={14} />
      </button>

      {#if editing === i}
        <button class="fixed inset-0 z-10 cursor-default" aria-label="Fermer" onclick={() => (editing = null)}></button>
        <div class="panel animate-pop absolute top-11 left-0 z-20 w-[260px] space-y-3 !bg-ink-800 p-4">
          <div>
            <span class="label">Nom</span>
            <input class="input" bind:value={d.name} maxlength="24" />
          </div>
          <div>
            <span class="label">FIP associé</span>
            <select
              class="input"
              value={d.serial ?? ""}
              onchange={(e) => app.assignSerial(i, (e.currentTarget as HTMLSelectElement).value || undefined)}
            >
              <option value="">Le prochain FIP branché</option>
              {#each serialChoices(i) as s}
                <option value={s}>{serialLabel(s)}</option>
              {/each}
            </select>
            <p class="mt-1.5 text-[11px] leading-snug text-ink-500">
              Chaque FIP est reconnu par son numéro de série, quel que soit le port USB. Choisir un FIP déjà pris échange les deux.
            </p>
          </div>
          <div class="flex gap-2">
            <button class="btn flex-1" disabled={!online} title={online ? "Affiche ce nom sur le FIP" : "FIP débranché"} onclick={() => api.identify(d.id)}>
              <ScanEye size={14} /> Identifier
            </button>
            <button class="btn btn-danger btn-icon" disabled={decks.length <= 1} title="Supprimer ce FIP et ses pages" onclick={() => { app.deleteDeck(i); editing = null; }}>
              <Trash size={14} />
            </button>
          </div>
        </div>
      {/if}
    </li>
  {/each}
</ul>
