<script lang="ts">
  import { app } from "./store.svelte";
  import { updates } from "./updates.svelte";
  import { api, isTauri } from "./api";
  import RefreshCw from "@lucide/svelte/icons/refresh-cw";
  import Download from "@lucide/svelte/icons/download";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import CircleCheck from "@lucide/svelte/icons/circle-check";

  const cfg = $derived(app.config);
  const mode = $derived(cfg?.updates?.mode ?? "ask");

  function setMode(m: "auto" | "ask" | "off") {
    if (!cfg) return;
    cfg.updates = { mode: m };
    if (m !== "off") updates.auto();
  }

  const busy = $derived(updates.phase === "checking" || updates.phase === "downloading" || updates.phase === "installing");
</script>

<section class="panel divide-y divide-white/5">
  <div class="flex items-center gap-6 p-5">
    <div class="flex-1">
      <div class="text-[13.5px] font-semibold">Mises à jour</div>
      <div class="text-[12.5px] text-ink-400">
        {#if mode === "auto"}Installées toutes seules dès qu'une nouvelle version sort sur GitHub (FlipDeck redémarre).
        {:else if mode === "ask"}FlipDeck te prévient quand une nouvelle version sort sur GitHub.
        {:else}Aucune vérification automatique.{/if}
      </div>
    </div>
    <div class="seg w-[300px]">
      <button aria-pressed={mode === "auto"} onclick={() => setMode("auto")}>Automatiques</button>
      <button aria-pressed={mode === "ask"} onclick={() => setMode("ask")}>Me demander</button>
      <button aria-pressed={mode === "off"} onclick={() => setMode("off")}>Désactivées</button>
    </div>
  </div>

  <div class="flex items-center gap-4 p-5">
    {#if updates.phase === "available" || updates.phase === "downloading" || updates.phase === "installing"}
      <div class="grid size-10 shrink-0 place-items-center rounded-xl bg-accent/15 text-accent-soft"><Download size={18} /></div>
      <div class="min-w-0 flex-1">
        <div class="text-[13.5px] font-semibold">FlipDeck {updates.version} est disponible</div>
        {#if updates.phase === "available"}
          <div class="mt-0.5 line-clamp-2 text-[12.5px] whitespace-pre-line text-ink-400">{updates.notes || "Nouvelle version publiée sur GitHub."}</div>
        {:else}
          <div class="mt-2 h-1.5 overflow-hidden rounded-full bg-ink-600">
            <div class="h-full rounded-full bg-accent transition-[width]" style="width: {Math.round(updates.progress * 100)}%"></div>
          </div>
          <div class="mt-1 text-[11.5px] text-ink-400">{updates.phase === "installing" ? "Installation, FlipDeck va redémarrer…" : `Téléchargement… ${Math.round(updates.progress * 100)} %`}</div>
        {/if}
      </div>
      {#if updates.phase === "available"}
        <button class="btn" onclick={() => api.openUrl(`https://github.com/Killians06/FlipDeck/releases/tag/v${updates.version}`)}>Nouveautés <ExternalLink size={13} /></button>
        <button class="btn btn-primary" onclick={() => updates.install()}><Download size={15} /> Installer et redémarrer</button>
      {/if}
    {:else}
      <div class="grid size-10 shrink-0 place-items-center rounded-xl bg-white/5 text-ink-300"><CircleCheck size={18} /></div>
      <div class="min-w-0 flex-1">
        <div class="text-[13.5px] font-semibold">Version {app.status?.version}</div>
        <div class="truncate text-[12.5px] {updates.phase === 'error' ? 'text-bad' : 'text-ink-400'}">
          {#if updates.phase === "checking"}Recherche d'une nouvelle version…
          {:else if updates.phase === "uptodate"}Tu as la dernière version.
          {:else if updates.phase === "error"}Vérification impossible : {updates.error}
          {:else if updates.lastCheck}Dernière vérification à {updates.lastCheck.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" })}
          {:else}Les nouvelles versions sont publiées sur github.com/Killians06/FlipDeck.{/if}
        </div>
      </div>
      <button class="btn" disabled={busy || !isTauri} onclick={() => updates.check()}>
        <RefreshCw size={15} class={updates.phase === "checking" ? "animate-spin" : ""} /> Rechercher
      </button>
    {/if}
  </div>
</section>
