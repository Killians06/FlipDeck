<script lang="ts">
  import ActionEditor from "./ActionEditor.svelte";
  import ActionIcon from "./ActionIcon.svelte";
  import KeyCombo from "./KeyCombo.svelte";
  import { app } from "./store.svelte";
  import { ACTION_TYPES, MEDIA, DISCORD_CMDS, defaultAction, describe } from "./actions";
  import type { Action, ActionType } from "./api";
  import Plus from "@lucide/svelte/icons/plus";
  import X from "@lucide/svelte/icons/x";
  import ChevronUp from "@lucide/svelte/icons/chevron-up";
  import ChevronDown from "@lucide/svelte/icons/chevron-down";

  let { action = $bindable(), depth = 0, allowNone = false }: { action?: Action | null; depth?: number; allowNone?: boolean } = $props();

  const types = $derived(depth > 0 ? ACTION_TYPES.filter((t) => t.type !== "multi") : ACTION_TYPES);
  let expanded = $state<number | null>(null);

  /** Pages du deck visé par une action Page (celui en cours d'édition par défaut). */
  function pageTargets(deckId?: string) {
    const decks = app.config?.decks ?? [];
    return (decks.find((d) => d.id === deckId) ?? app.deck)?.pages ?? [];
  }

  function setType(t: ActionType) {
    if (action?.type === t) return;
    action = defaultAction(t);
  }

  function moveStep(i: number, d: number) {
    if (action?.type !== "multi") return;
    const j = i + d;
    if (j < 0 || j >= action.steps.length) return;
    [action.steps[i], action.steps[j]] = [action.steps[j], action.steps[i]];
    expanded = j;
  }
</script>

<div class="space-y-4">
  <div class="grid grid-cols-3 gap-1.5">
    {#if allowNone}
      <button
        class="flex h-[54px] flex-col items-center justify-center gap-1 rounded-[10px] border text-[11.5px] font-medium transition
          {!action ? 'border-accent/60 bg-accent/12 text-ink-100' : 'border-white/6 bg-ink-900 text-ink-400 hover:border-white/14 hover:text-ink-200'}"
        onclick={() => (action = null)}
      >
        <ActionIcon type={null} size={16} />Rien
      </button>
    {/if}
    {#each types as t (t.type)}
      <button
        class="flex h-[54px] flex-col items-center justify-center gap-1 rounded-[10px] border text-[11.5px] font-medium transition
          {action?.type === t.type ? 'border-accent/60 bg-accent/12 text-ink-100 shadow-[0_0_16px_-6px_rgb(124_92_255)]' : 'border-white/6 bg-ink-900 text-ink-400 hover:border-white/14 hover:text-ink-200'}"
        title={t.hint}
        onclick={() => setType(t.type)}
      >
        <ActionIcon type={t.type} size={16} class={action?.type === t.type ? "text-accent-soft" : ""} />
        {t.label}
      </button>
    {/each}
  </div>

  {#if action}
    <div class="animate-fade-in space-y-3">
      {#if action.type === "keys"}
        <KeyCombo bind:value={action.keys} />
      {:else if action.type === "media"}
        <div class="grid grid-cols-2 gap-1.5">
          {#each MEDIA as m}
            <button
              class="h-9 rounded-lg border px-3 text-left text-[12.5px] transition {action.media === m.value ? 'border-accent/60 bg-accent/12 text-ink-100' : 'border-white/6 bg-ink-900 text-ink-300 hover:text-ink-100'}"
              onclick={() => { if (action?.type === "media") action.media = m.value; }}>{m.label}</button
            >
          {/each}
        </div>
      {:else if action.type === "run"}
        <div>
          <span class="label">Programme, fichier ou dossier</span>
          <input class="input font-mono text-[12.5px]" bind:value={action.path} placeholder="notepad.exe  ·  %USERPROFILE%\Documents" spellcheck="false" />
        </div>
        <div>
          <span class="label">Arguments</span>
          <input class="input font-mono text-[12.5px]" bind:value={action.args} placeholder="facultatif" spellcheck="false" />
        </div>
        <p class="text-[11.5px] text-ink-500">Les variables comme <span class="font-mono text-ink-400">%USERPROFILE%</span> sont développées.</p>
      {:else if action.type === "url"}
        <div>
          <span class="label">Adresse</span>
          <input class="input font-mono text-[12.5px]" bind:value={action.url} placeholder="https://…" spellcheck="false" />
        </div>
      {:else if action.type === "text"}
        <div>
          <span class="label">Texte à taper</span>
          <textarea class="input" rows="4" bind:value={action.text} placeholder="Cordialement,&#10;Killians"></textarea>
        </div>
      {:else if action.type === "page"}
        {#if (app.config?.decks.length ?? 0) > 1}
          <div>
            <span class="label">Sur quel FIP</span>
            <select
              class="input"
              value={action.deck ?? ""}
              onchange={(e) => {
                if (action?.type !== "page") return;
                const v = (e.currentTarget as HTMLSelectElement).value;
                action.deck = v || undefined;
                // Un numéro de page n'a de sens que pour le FIP choisi.
                if (!["next", "prev"].includes(action.target)) action.target = "next";
              }}
            >
              <option value="">Ce FIP (celui où l'action est déclenchée)</option>
              {#each app.config?.decks ?? [] as d}
                <option value={d.id}>{d.name}{d.id === app.deck?.id ? " (ce deck)" : ""}</option>
              {/each}
              <option value="all">Tous les FIP</option>
            </select>
          </div>
        {/if}
        <div>
          <span class="label">Aller à</span>
          <select class="input" bind:value={action.target}>
            <option value="next">Page suivante</option>
            <option value="prev">Page précédente</option>
            {#if action.deck !== "all"}
              {#each pageTargets(action.deck) as p, i}
                <option value={String(i + 1)}>{i + 1}. {p.name}</option>
              {/each}
            {/if}
          </select>
        </div>
      {:else if action.type === "discord"}
        <div class="space-y-1.5">
          {#each DISCORD_CMDS as d}
            <button
              class="flex h-10 w-full items-center gap-3 rounded-lg border px-3 text-left text-[12.5px] transition {action.command === d.value ? 'border-blurple/70 bg-blurple/15 text-ink-100' : 'border-white/6 bg-ink-900 text-ink-300 hover:text-ink-100'}"
              onclick={() => { if (action?.type === "discord") action.command = d.value; }}
            >
              <span class="size-3.5 rounded-full border-2 {action.command === d.value ? 'border-blurple bg-blurple shadow-[inset_0_0_0_2px_#0d0d13]' : 'border-ink-500'}"></span>
              {d.label}
            </button>
          {/each}
        </div>
      {:else if action.type === "multi"}
        <div class="flex items-center justify-between">
          <span class="label !mb-0">Étapes</span>
          <label class="flex items-center gap-2 text-[12px] text-ink-400">
            Pause
            <input type="number" min="0" step="50" class="input !h-8 !w-20 !px-2 text-right" bind:value={action.delayMs} />
            ms
          </label>
        </div>
        <ol class="space-y-1.5">
          {#each action.steps as step, i (i)}
            <li class="rounded-[10px] border border-white/6 bg-ink-900/70">
              <div class="flex items-center gap-2 py-1.5 pr-1.5 pl-2.5">
                <span class="grid size-5 place-items-center rounded-full bg-white/6 text-[10px] font-bold text-ink-300">{i + 1}</span>
                <button class="flex min-w-0 flex-1 items-center gap-2 text-left text-[12.5px]" onclick={() => (expanded = expanded === i ? null : i)}>
                  <ActionIcon type={step.type} size={14} class="shrink-0 text-accent-soft" />
                  <span class="truncate text-ink-200">{describe(step, app.config?.decks)}</span>
                </button>
                <button class="btn btn-ghost btn-icon !h-7 !w-7" title="Monter" onclick={() => moveStep(i, -1)}><ChevronUp size={14} /></button>
                <button class="btn btn-ghost btn-icon !h-7 !w-7" title="Descendre" onclick={() => moveStep(i, 1)}><ChevronDown size={14} /></button>
                <button class="btn btn-ghost btn-icon btn-danger !h-7 !w-7" title="Supprimer" onclick={() => { if (action?.type === 'multi') action.steps.splice(i, 1); }}><X size={14} /></button>
              </div>
              {#if expanded === i}
                <div class="border-t border-white/5 p-3">
                  <ActionEditor bind:action={action.steps[i]} depth={depth + 1} />
                </div>
              {/if}
            </li>
          {/each}
        </ol>
        <button class="btn w-full border-dashed" onclick={() => { if (action?.type === 'multi') { action.steps.push(defaultAction('keys')); expanded = action.steps.length - 1; } }}>
          <Plus size={15} /> Ajouter une étape
        </button>
      {/if}
    </div>
  {/if}
</div>
