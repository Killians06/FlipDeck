<script lang="ts">
  import { app } from "./store.svelte";
  import { isTauri } from "./api";
  import { updates } from "./updates.svelte";
  import Download from "@lucide/svelte/icons/download";
  import Minus from "@lucide/svelte/icons/minus";
  import Square from "@lucide/svelte/icons/square";
  import X from "@lucide/svelte/icons/x";
  import Check from "@lucide/svelte/icons/check";
  import Loader from "@lucide/svelte/icons/loader-circle";

  async function win() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow();
  }

  const driver = $derived(app.status?.engine.driver ?? "");
  const panels = $derived(app.status?.engine.panels.length ?? 0);
  const fip = $derived.by(() => {
    if (driver === "starting" || driver === "") return { color: "bg-ink-400", text: "Driver…" };
    if (driver !== "ok") return { color: "bg-bad", text: "Driver FIP absent" };
    if (panels === 0) return { color: "bg-warn", text: "Aucun FIP branché" };
    return { color: "bg-ok", text: panels > 1 ? `${panels} FIP connectés` : "FIP connecté" };
  });
  const dc = $derived.by(() => {
    const s = app.discord?.status;
    if (s === "ready") return { color: "bg-ok", text: app.discord?.channelName ? `Discord · ${app.discord.channelName}` : "Discord" };
    if (s === "disabled" || !s) return { color: "bg-ink-500", text: "Discord off" };
    if (s === "error") return { color: "bg-bad", text: "Discord : erreur" };
    if (s === "authorizing") return { color: "bg-warn", text: "Discord : autorisation" };
    return { color: "bg-warn", text: s === "notRunning" ? "Discord fermé" : "Discord…" };
  });
</script>

<header data-tauri-drag-region class="flex h-11 shrink-0 items-center gap-3 border-b border-white/5 bg-ink-950/80 pl-4 backdrop-blur">
  <div data-tauri-drag-region class="flex items-center gap-2.5">
    <div class="grid size-6 place-items-center rounded-[7px] bg-gradient-to-br from-accent-soft to-accent shadow-[0_0_14px_-2px_rgb(124_92_255/0.8)]">
      <div class="flex flex-col gap-[2px]">
        <span class="h-[3px] w-3 rounded-full bg-white"></span>
        <span class="h-[3px] w-3 rounded-full bg-white/55"></span>
        <span class="h-[3px] w-2 rounded-full bg-white/55"></span>
      </div>
    </div>
    <span data-tauri-drag-region class="text-[13.5px] font-semibold tracking-tight">FlipDeck</span>
  </div>

  <div data-tauri-drag-region class="ml-3 flex items-center gap-2">
    <span class="chip"><span class="dot {fip.color}"></span>{fip.text}</span>
    <span class="chip"><span class="dot {dc.color}"></span>{dc.text}</span>
    {#if updates.phase === "available" || updates.phase === "downloading" || updates.phase === "installing"}
      <button class="chip no-drag !border-accent/40 !bg-accent/15 !text-[#d9d0ff] hover:!bg-accent/25" onclick={() => (app.view = "settings")}>
        <Download size={12} />
        {updates.phase === "available" ? `Mise à jour ${updates.version}` : `Mise à jour… ${Math.round(updates.progress * 100)} %`}
      </button>
    {/if}
  </div>

  <div data-tauri-drag-region class="flex-1 self-stretch"></div>

  <div class="flex items-center gap-1.5 pr-1 text-[12px] text-ink-400">
    {#if app.saveState === "saved"}
      <Check size={13} class="text-ok" /> Enregistré
    {:else if app.saveState === "error"}
      <span class="text-bad">Erreur d'enregistrement</span>
    {:else}
      <Loader size={13} class="animate-spin" /> Enregistrement…
    {/if}
  </div>

  {#if isTauri}
    <div class="flex h-full">
      <button class="grid w-11 place-items-center text-ink-400 hover:bg-white/6 hover:text-ink-100" title="Réduire" onclick={async () => (await win()).minimize()}>
        <Minus size={15} />
      </button>
      <button class="grid w-11 place-items-center text-ink-400 hover:bg-white/6 hover:text-ink-100" title="Agrandir" onclick={async () => (await win()).toggleMaximize()}>
        <Square size={12} />
      </button>
      <button class="grid w-11 place-items-center text-ink-400 hover:bg-[#e81123] hover:text-white" title="Fermer (FlipDeck reste dans la zone de notification)" onclick={async () => (await win()).close()}>
        <X size={16} />
      </button>
    </div>
  {:else}
    <div class="w-3"></div>
  {/if}
</header>
