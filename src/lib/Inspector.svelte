<script lang="ts">
  import { app } from "./store.svelte";
  import { api } from "./api";
  import ActionEditor from "./ActionEditor.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import IconPicker from "./IconPicker.svelte";
  import Play from "@lucide/svelte/icons/play";
  import Eraser from "@lucide/svelte/icons/eraser";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";
  import Headphones from "@lucide/svelte/icons/headphones";
  import Speaker from "@lucide/svelte/icons/speaker";
  import MousePointer from "@lucide/svelte/icons/mouse-pointer-click";
  import { METRICS, metricLabel } from "./metrics";

  const row = $derived(app.selectedRow);
  const page = $derived(app.page);
  const btn = $derived(row !== null && page ? page.buttons[row] : undefined);
  const empty = $derived(!btn || (!btn.action && !btn.label?.trim()));

  async function test() {
    if (!btn?.action) return;
    try {
      await api.testAction($state.snapshot(btn.action));
      app.toast("ok", "Action envoyée");
    } catch (e) {
      app.toast("error", String(e));
    }
  }

  function clear() {
    if (page && row !== null) page.buttons[row] = {};
  }
</script>

<aside class="flex w-[360px] shrink-0 flex-col border-l border-white/5 bg-ink-900/40">
  {#if page && row !== null && btn}
    <div class="flex items-center gap-3 border-b border-white/5 px-5 py-4">
      <div class="grid size-9 place-items-center rounded-[10px] bg-white/5 font-mono text-[12px] font-bold text-ink-200 ring-1 ring-white/8">S{row + 1}</div>
      <div class="min-w-0 flex-1">
        <div class="text-[14px] font-semibold">Bouton {row + 1}</div>
        <div class="truncate text-[12px] text-ink-400">{page.name}</div>
      </div>
      <button class="btn btn-ghost btn-icon" title="Monter" disabled={row === 0} onclick={() => app.swapRows(row, row - 1)}><ChevronUp size={16} /></button>
      <button class="btn btn-ghost btn-icon" title="Descendre" disabled={row === 5} onclick={() => app.swapRows(row, row + 1)}><ChevronDown size={16} /></button>
    </div>

    <div class="flex-1 space-y-6 overflow-y-auto px-5 py-5">
      {#if page.type === "discord" && empty}
        <div class="rounded-xl border border-blurple/25 bg-blurple/8 p-4">
          <div class="flex items-center gap-2 text-[13px] font-semibold text-[#c3c8ff]"><Headphones size={15} /> Ligne réservée au salon vocal</div>
          <p class="mt-1.5 text-[12.5px] leading-relaxed text-ink-300">
            Sur une page Discord, les lignes vides affichent les personnes de ton salon. Appuyer sur le bouton en face sélectionne la personne,
            la molette droite règle son volume.
          </p>
          <p class="mt-2 text-[12px] text-ink-400">Donne un libellé ou une action pour transformer cette ligne en bouton.</p>
        </div>
      {/if}
      {#if page.type === "audio" && empty}
        <div class="rounded-xl border border-[#3b9cff]/25 bg-[#3b9cff]/8 p-4">
          <div class="flex items-center gap-2 text-[13px] font-semibold text-[#a9d4ff]"><Speaker size={15} /> Ligne réservée aux sorties audio</div>
          <p class="mt-1.5 text-[12.5px] leading-relaxed text-ink-300">
            Sur une page Son, les lignes vides affichent les sorties audio du PC. Appuyer sur le bouton en face la choisit comme sortie par défaut.
            Avec plus de sorties que de lignes libres, la molette gauche fait défiler la liste.
          </p>
          <p class="mt-2 text-[12px] text-ink-400">Donne un libellé ou une action pour transformer cette ligne en bouton.</p>
        </div>
      {/if}

      <section>
        <span class="label">Affiche</span>
        <div class="seg">
          <button aria-pressed={!btn.metric} onclick={() => { if (btn) btn.metric = undefined; }}>Un bouton</button>
          <button aria-pressed={!!btn.metric} onclick={() => { if (btn && !btn.metric) btn.metric = "cpu"; }}>Une info système</button>
        </div>
        {#if btn.metric}
          <div class="mt-2.5 grid grid-cols-4 gap-1.5">
            {#each METRICS as m (m.id)}
              {@const Icon = m.icon}
              <button
                class="flex h-[54px] flex-col items-center justify-center gap-1 rounded-[10px] border text-[11.5px] font-medium transition
                  {btn.metric === m.id ? 'border-accent/60 bg-accent/12 text-ink-100 shadow-[0_0_16px_-6px_rgb(124_92_255)]' : 'border-white/6 bg-ink-900 text-ink-400 hover:border-white/14 hover:text-ink-200'}"
                title={m.hint}
                onclick={() => { if (btn) btn.metric = m.id; }}
              >
                <Icon size={16} strokeWidth={1.9} class={btn.metric === m.id ? "text-accent-soft" : ""} />
                {m.label}
              </button>
            {/each}
          </div>
          <p class="mt-2 text-[11.5px] leading-snug text-ink-500">
            Mis à jour chaque seconde. GPU et VRAM viennent des compteurs de Windows (NVIDIA, AMD ou Intel).
          </p>
        {/if}
      </section>

      <section>
        <span class="label">{btn.metric ? "Titre" : "Libellé"}</span>
        <input
          class="input"
          bind:value={btn.label}
          placeholder={btn.metric ? metricLabel(btn.metric) : page.type === "discord" ? "Vide = membre du salon" : page.type === "audio" ? "Vide = sortie audio" : btn.action?.type === "audio" ? "Vide = nom de la sortie" : "Ex. Lecture / Pause"}
          maxlength="40"
        />
      </section>

      <section>
        <span class="label">Couleur</span>
        <ColorPicker bind:value={btn.color} fallback={app.config?.display.accent} />
      </section>

      {#if !btn.metric}
        <section>
          <span class="label">Icône</span>
          <IconPicker bind:value={btn.icon} />
        </section>
      {/if}

      <section>
        <span class="label">{btn.metric ? "Action à l'appui (facultatif)" : "Action"}</span>
        <ActionEditor bind:action={btn.action} allowNone />
      </section>
    </div>

    <div class="flex gap-2 border-t border-white/5 p-4">
      <button class="btn btn-primary flex-1" disabled={!btn.action} onclick={test}><Play size={14} fill="currentColor" /> Tester l'action</button>
      <button class="btn btn-danger" title="Vider ce bouton" disabled={empty} onclick={clear}><Eraser size={15} /> Vider</button>
    </div>
  {:else}
    <div class="flex flex-1 flex-col items-center justify-center gap-3 p-8 text-center">
      <div class="grid size-12 place-items-center rounded-2xl bg-white/4 text-ink-400 ring-1 ring-white/6"><MousePointer size={20} /></div>
      <div class="text-[14px] font-semibold">Choisis un bouton</div>
      <p class="text-[12.5px] leading-relaxed text-ink-400">Clique sur une touche S1 à S6 ou directement sur l'écran pour la configurer.</p>
    </div>
  {/if}
</aside>
