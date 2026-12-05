<script lang="ts">
  import { app } from "./store.svelte";
  import { api, type DeckConfig } from "./api";
  import { describe } from "./actions";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";

  let { scale = 1.6 }: { scale?: number } = $props();
  const W = $derived(Math.round(320 * scale));
  const H = $derived(Math.round(240 * scale));
  const ROW = $derived(H / 6);

  let src = $state<string>("");
  let seq = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  // Aperçu rendu par le backend (exactement ce que le FIP affichera).
  $effect(() => {
    const cfg = $state.snapshot(app.config) as DeckConfig | null;
    const deckId = app.deck?.id ?? "";
    const page = app.pageIndex;
    const row = app.selectedRow;
    void app.discord; // la page Discord dépend de l'état vocal
    void app.metricsTick; // les lignes d'information système changent chaque seconde
    void app.audio; // sortie audio en cours, volume
    if (!cfg) return;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      const id = ++seq;
      const url = await api.renderPreview(cfg, deckId, page, row);
      if (id === seq) src = url;
    }, 40);
  });

  const page = $derived(app.page);
  const knobs = $derived(app.deck?.knobs);
  const isDiscord = $derived(page?.type === "discord");
  const arrowsCaptured = $derived((app.config?.display.arrows ?? "pages") !== "system");
  const arrowsInverted = $derived(app.config?.display.arrows === "pages-inverted");

  function lit(i: number) {
    const b = page?.buttons[i];
    if (!b) return false;
    if (b.action || b.label?.trim() || b.metric) return true;
    if (page?.type === "audio") return (app.audio?.devices.length ?? 0) > 0;
    return isDiscord && (app.discord?.members.length ?? 0) > 0;
  }

  function onScreenClick(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const y = e.clientY - r.top;
    app.selectedRow = Math.max(0, Math.min(5, Math.floor(y / (r.height / 6))));
  }

  function step(delta: number) {
    const n = app.deck?.pages.length ?? 1;
    app.pageIndex = (app.pageIndex + delta + n) % n;
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    step(e.deltaY > 0 ? 1 : -1);
  }
</script>

<div class="relative select-none">
  <!-- Boîtier -->
  <div
    class="relative rounded-[30px] p-[3px]"
    style="background: linear-gradient(160deg, #3a3a46 0%, #17171d 35%, #0c0c10 70%, #26262e 100%); box-shadow: 0 40px 80px -30px rgb(0 0 0 / 0.9), 0 0 0 1px rgb(0 0 0 / 0.6);"
  >
    <div class="relative rounded-[27px] px-7 pt-7 pb-6" style="background: radial-gradient(120% 90% at 30% 0%, #23232b 0%, #141419 55%, #0e0e12 100%);">
      <!-- Vis -->
      {#each [["left-3 top-3"], ["right-3 top-3"], ["left-3 bottom-3"], ["right-3 bottom-3"]] as [pos]}
        <span class="absolute {pos} size-2 rounded-full" style="background: radial-gradient(circle at 35% 35%, #4a4a55, #1a1a20); box-shadow: inset 0 0 0 0.5px #000;"></span>
      {/each}

      <div class="flex items-stretch gap-5">
        <!-- Boutons S1..S6 -->
        <div class="flex flex-col" style="height: {H}px">
          {#each Array(6) as _, i}
            <div class="flex items-center gap-2" style="height: {ROW}px">
              <span class="w-4 text-right font-mono text-[10px] font-semibold text-ink-500">S{i + 1}</span>
              <button
                class="relative h-[42px] w-[30px] rounded-[7px] transition active:translate-y-px
                  {app.selectedRow === i ? 'outline-2 outline-offset-[3px] outline-accent' : ''}"
                style="background: linear-gradient(180deg, #34343e, #1c1c22); box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.12), 0 3px 0 #08080a, 0 4px 8px rgb(0 0 0 / 0.5);"
                title={page?.buttons[i]?.label || (isDiscord ? "Membre du salon" : "Vide")}
                onclick={() => (app.selectedRow = i)}
              >
                <span
                  class="absolute top-1/2 left-1/2 h-[18px] w-[4px] -translate-x-1/2 -translate-y-1/2 rounded-full transition"
                  style={lit(i)
                    ? "background: #ffb648; box-shadow: 0 0 8px 1px rgb(255 170 50 / 0.85), 0 0 2px #fff7e0 inset;"
                    : "background: #2a2a30;"}
                ></span>
              </button>
            </div>
          {/each}
        </div>

        <!-- Écran -->
        <div class="relative rounded-[6px] p-[6px]" style="background: #050506; box-shadow: inset 0 0 0 1px #000, inset 0 2px 10px rgb(0 0 0 / 0.9), 0 0 0 1px rgb(255 255 255 / 0.05);">
          <button class="relative block overflow-hidden rounded-[2px]" style="width: {W}px; height: {H}px;" onclick={onScreenClick} aria-label="Écran du FIP">
            {#if src}
              <img {src} alt="" class="block h-full w-full" style="image-rendering: auto;" draggable="false" />
            {:else}
              <div class="h-full w-full animate-pulse bg-ink-900"></div>
            {/if}
            <!-- Reflet de la vitre -->
            <span class="pointer-events-none absolute inset-0" style="background: linear-gradient(115deg, rgb(255 255 255 / 0.07) 0%, rgb(255 255 255 / 0.015) 32%, transparent 33%);"></span>
          </button>
        </div>

      </div>

      <!-- Molettes -->
      <div class="mt-6 flex items-center justify-between px-1">
        {@render knob("left", "Molette gauche", isDiscord ? "Choisir une personne" : `${describe(knobs?.left.counterClockwise, app.config?.decks)} · ${describe(knobs?.left.clockwise, app.config?.decks)}`)}

        <!-- Flèches de page, entre les deux molettes comme sur le FIP -->
        <div class="flex flex-col items-center gap-1.5">
          <div class="flex gap-2.5">
            {#each [{ Icon: ChevronUp, d: -1, t: "Page précédente" }, { Icon: ChevronDown, d: 1, t: "Page suivante" }] as { Icon, d, t }}
              <button
                class="grid h-8 w-10 place-items-center rounded-[8px] transition active:translate-y-px {arrowsCaptured ? 'text-ink-300 hover:text-accent-soft' : 'cursor-default text-ink-500 opacity-60'}"
                style="background: linear-gradient(180deg, #2f2f38, #18181d); box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.1), 0 3px 0 #08080a, 0 4px 8px rgb(0 0 0 / 0.45);"
                title={arrowsCaptured ? t : "Flèches laissées au driver (autres applis, écrans Saitek)"}
                onclick={() => arrowsCaptured && step(arrowsInverted ? -d : d)}
              >
                <Icon size={16} strokeWidth={2.2} />
              </button>
            {/each}
          </div>
          <span class="font-mono text-[9.5px] tracking-[0.25em] text-ink-500 uppercase">Page</span>
        </div>

        {@render knob("right", "Molette droite", isDiscord ? "Volume de la personne" : `${describe(knobs?.right.counterClockwise, app.config?.decks)} · ${describe(knobs?.right.clockwise, app.config?.decks)}`)}
      </div>
    </div>
  </div>
</div>

{#snippet knob(side: "left" | "right", title: string, hint: string)}
  <div class="flex items-center gap-3 {side === 'right' ? 'flex-row-reverse text-right' : ''}">
    <button
      class="group relative size-14 rounded-full transition active:scale-[0.97]"
      style="background: conic-gradient(from 0deg, #2b2b33, #121216, #2b2b33, #121216, #2b2b33); box-shadow: 0 6px 14px rgb(0 0 0 / 0.6), inset 0 0 0 1px rgb(255 255 255 / 0.06);"
      title={side === "left" ? "Molette gauche : clic = page suivante, molette de la souris pour naviguer" : title}
      onclick={() => side === "left" && step(1)}
      oncontextmenu={(e) => { if (side === "left") { e.preventDefault(); step(-1); } }}
      onwheel={side === "left" ? onWheel : undefined}
    >
      <span class="absolute inset-[7px] rounded-full" style="background: radial-gradient(circle at 40% 30%, #3a3a44, #18181d 70%); box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.1);"></span>
      <span class="absolute top-[9px] left-1/2 h-[9px] w-[2.5px] -translate-x-1/2 rounded-full bg-ink-300 transition group-hover:bg-accent-soft"></span>
    </button>
    <div class="max-w-[170px]">
      <div class="text-[11.5px] font-semibold text-ink-300">{title}</div>
      <div class="truncate text-[11px] text-ink-500">{hint}</div>
    </div>
  </div>
{/snippet}
