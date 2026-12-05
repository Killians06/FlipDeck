<script lang="ts">
  import { app } from "./store.svelte";
  import { api, isTauri, pickFile, type Knob } from "./api";
  import { describe } from "./actions";
  import ActionEditor from "./ActionEditor.svelte";
  import ActionIcon from "./ActionIcon.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import UpdatesCard from "./UpdatesCard.svelte";
  import Switch from "./Switch.svelte";
  import RotateCw from "@lucide/svelte/icons/rotate-cw";
  import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
  import FolderOpen from "@lucide/svelte/icons/folder-open";
  import Upload from "@lucide/svelte/icons/upload";
  import Download from "@lucide/svelte/icons/download";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Usb from "@lucide/svelte/icons/usb";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import { onMount } from "svelte";

  const cfg = $derived(app.config);
  let open = $state<string | null>(null);
  let autostart = $state(false);
  let confirmReset = $state(false);

  onMount(async () => {
    if (!isTauri) return;
    const a = await import("@tauri-apps/plugin-autostart");
    autostart = await a.isEnabled();
  });

  async function setAutostart(v: boolean) {
    const a = await import("@tauri-apps/plugin-autostart");
    try {
      v ? await a.enable() : await a.disable();
    } catch (e) {
      app.toast("error", String(e));
      autostart = !v;
    }
  }

  async function importCfg() {
    const p = await pickFile([{ name: "Configuration", extensions: ["json"] }]);
    if (!p) return;
    try {
      app.replaceConfig(await api.importConfig(p));
      await app.refreshIcons();
      app.toast("ok", "Configuration importée");
    } catch (e) {
      app.toast("error", String(e));
    }
  }

  async function exportCfg() {
    const p = await pickFile([{ name: "Configuration", extensions: ["json"] }], true);
    if (!p) return;
    await api.exportConfig(p);
    app.toast("ok", "Configuration exportée");
  }

  async function reset() {
    app.replaceConfig(await api.resetConfig());
    confirmReset = false;
    app.toast("ok", "Configuration par défaut restaurée");
  }

  const driver = $derived(app.status?.engine);
  const DIRS = [
    { dir: "counterClockwise", label: "Sens anti-horaire", Icon: RotateCcw },
    { dir: "clockwise", label: "Sens horaire", Icon: RotateCw },
  ] as const;
</script>

<div class="flex-1 overflow-y-auto">
  <div class="mx-auto max-w-[860px] space-y-8 p-8">
    <div>
      <h1 class="text-[22px] font-semibold tracking-tight">Réglages</h1>
      <p class="mt-1 text-[13px] text-ink-400">Molettes, écran, démarrage et fichiers de configuration.</p>
    </div>

    <!-- Matériel -->
    <section class="panel flex items-center gap-4 p-5">
      <div class="grid size-11 place-items-center rounded-xl {driver?.driver === 'ok' ? 'bg-ok/12 text-ok' : 'bg-bad/12 text-bad'}"><Usb size={20} /></div>
      <div class="min-w-0 flex-1">
        <div class="text-[14px] font-semibold">
          {#if driver?.driver === "ok"}
            {driver.panels.length === 0 ? "Driver prêt · aucun FIP branché" : `${driver.panels.length} Flight Instrument Panel${driver.panels.length > 1 ? "s" : ""} connecté${driver.panels.length > 1 ? "s" : ""}`}
          {:else if driver?.driver === "starting"}Chargement du driver…
          {:else}Driver Logitech indisponible{/if}
        </div>
        <div class="truncate text-[12.5px] text-ink-400">
          {driver?.driverMessage ?? (driver?.panels.length ? driver.panels.map((p) => `0x${p.id} · page ${p.page + 1}`).join("  ·  ") : "Branche un FIP : il est détecté à chaud.")}
        </div>
      </div>
      {#if driver?.driver === "missing"}
        <button class="btn" onclick={() => api.openUrl("https://support.logi.com/hc/en-us/articles/360024848713")}>Driver 8.0.134 <ExternalLink size={13} /></button>
      {/if}
    </section>

    <!-- Molettes -->
    {#if cfg}
      <section class="space-y-3">
        <div class="flex items-end gap-4">
          <div class="flex-1">
            <h2 class="text-[15px] font-semibold">Molettes{cfg.decks.length > 1 ? ` · ${app.deck?.name}` : ""}</h2>
            <p class="text-[12.5px] text-ink-400">Sur les pages de boutons. Sur une page Discord, elles choisissent une personne et règlent son volume.</p>
          </div>
          {#if cfg.decks.length > 1}
            <div class="seg max-w-[360px]">
              {#each cfg.decks as d, i (d.id)}
                <button aria-pressed={app.deckIndex === i} class="truncate px-2" onclick={() => app.selectDeck(i)}>{d.name}</button>
              {/each}
            </div>
          {/if}
        </div>
        <div class="grid grid-cols-2 gap-3">
          {#each [["left", "Molette gauche"], ["right", "Molette droite"]] as [side, title]}
            {@const knob = app.deck!.knobs[side as "left" | "right"] as Knob}
            <div class="panel p-4">
              <div class="mb-3 text-[13px] font-semibold">{title}</div>
              {#each DIRS as { dir, label, Icon }}
                {@const key = `${side}-${dir}`}
                {@const a = knob[dir as "clockwise" | "counterClockwise"]}
                <div class="mb-2 rounded-[10px] border border-white/6 bg-ink-900/70 last:mb-0">
                  <button class="flex w-full items-center gap-3 px-3 py-2.5 text-left" onclick={() => (open = open === key ? null : key)}>
                    <Icon size={15} class="text-ink-400" />
                    <div class="min-w-0 flex-1">
                      <div class="text-[11px] text-ink-400">{label}</div>
                      <div class="flex items-center gap-1.5 truncate text-[13px]"><ActionIcon type={a?.type} size={13} class="text-accent-soft" /> {describe(a, cfg.decks)}</div>
                    </div>
                  </button>
                  {#if open === key}
                    <div class="border-t border-white/5 p-3">
                      <ActionEditor bind:action={knob[dir as "clockwise" | "counterClockwise"]} allowNone depth={1} />
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          {/each}
        </div>
      </section>

      <!-- Écran -->
      <section class="panel divide-y divide-white/5">
        <div class="flex items-center gap-6 p-5">
          <div class="flex-1">
            <div class="text-[13.5px] font-semibold">Couleur d'accent</div>
            <div class="text-[12.5px] text-ink-400">Utilisée par les boutons sans couleur et la pagination.</div>
          </div>
          <ColorPicker bind:value={cfg.display.accent} allowAuto={false} />
        </div>
        <div class="flex items-center gap-6 p-5">
          <div class="flex-1">
            <div class="text-[13.5px] font-semibold">Bande latérale</div>
            <div class="text-[12.5px] text-ink-400">Nom de la page à la verticale et points de pagination, à droite de l'écran.</div>
          </div>
          <Switch bind:checked={cfg.display.showStrip} />
        </div>
        <div class="flex items-center gap-6 p-5">
          <div class="flex-1">
            <div class="text-[13.5px] font-semibold">Flèches PAGE du FIP</div>
            <div class="text-[12.5px] text-ink-400">
              {#if (cfg.display.arrows ?? "pages") === "system"}
                Laissées au driver : elles basculent vers les autres applis et les écrans Saitek.
              {:else}
                Elles font défiler les pages de FlipDeck, sans jamais afficher les écrans Saitek.
              {/if}
            </div>
          </div>
          <div class="seg w-[300px]">
            <button aria-pressed={(cfg.display.arrows ?? "pages") === "pages"} onclick={() => (cfg.display.arrows = "pages")}>FlipDeck</button>
            <button aria-pressed={cfg.display.arrows === "pages-inverted"} onclick={() => (cfg.display.arrows = "pages-inverted")} title="Si haut et bas sont inversés sur ton FIP">Inversées</button>
            <button aria-pressed={cfg.display.arrows === "system"} onclick={() => (cfg.display.arrows = "system")}>Driver</button>
          </div>
        </div>
        <div class="flex items-center gap-6 p-5">
          <div class="flex-1">
            <div class="text-[13.5px] font-semibold">Lancer au démarrage de Windows</div>
            <div class="text-[12.5px] text-ink-400">FlipDeck démarre réduit dans la zone de notification.</div>
          </div>
          <Switch bind:checked={autostart} onchange={setAutostart} />
        </div>
      </section>

      <UpdatesCard />

      <!-- Fichiers -->
      <section class="panel space-y-4 p-5">
        <div>
          <div class="text-[13.5px] font-semibold">Configuration</div>
          <div class="mt-1 truncate font-mono text-[11.5px] text-ink-400" title={app.status?.configDir}>{app.status?.configDir}\config.json</div>
          <div class="mt-1 text-[12px] text-ink-500">Rechargée automatiquement si tu l'édites à la main.</div>
        </div>
        <div class="flex flex-wrap gap-2">
          <button class="btn" onclick={() => api.openConfigDir()}><FolderOpen size={15} /> Ouvrir le dossier</button>
          <button class="btn" onclick={importCfg}><Upload size={15} /> Importer (ancien FipDeck compris)</button>
          <button class="btn" onclick={exportCfg}><Download size={15} /> Exporter</button>
          <div class="relative ml-auto">
            <button class="btn btn-danger" onclick={() => (confirmReset = true)}><RefreshCw size={15} /> Réinitialiser</button>
            {#if confirmReset}
              <button class="fixed inset-0 z-10 cursor-default" aria-label="Annuler" onclick={() => (confirmReset = false)}></button>
              <div class="panel animate-pop absolute right-0 bottom-11 z-20 w-72 !bg-ink-800 p-4">
                <div class="text-[13px] font-semibold">Revenir à la configuration par défaut ?</div>
                <p class="mt-1 text-[12px] text-ink-400">Toutes tes pages seront remplacées. Exporte-les d'abord si besoin.</p>
                <div class="mt-3 flex justify-end gap-2">
                  <button class="btn" onclick={() => (confirmReset = false)}>Annuler</button>
                  <button class="btn !bg-bad/90 !text-white" onclick={reset}>Réinitialiser</button>
                </div>
              </div>
            {/if}
          </div>
        </div>
      </section>

      <p class="pb-4 text-center text-[11.5px] text-ink-500">FlipDeck {app.status?.version} · Rust + Tauri · Svelte</p>
    {/if}
  </div>
</div>
