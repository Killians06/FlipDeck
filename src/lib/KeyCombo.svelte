<script lang="ts">
  let { value = $bindable("") }: { value: string } = $props();

  const MODS = [
    { id: "CTRL", label: "Ctrl" },
    { id: "SHIFT", label: "Shift" },
    { id: "ALT", label: "Alt" },
    { id: "WIN", label: "Win" },
  ];
  const MOD_IDS = new Set(["CTRL", "CONTROL", "SHIFT", "ALT", "WIN", "LWIN"]);

  let recording = $state(false);
  let manual = $state(false);

  const parts = $derived(value.split("+").map((s) => s.trim().toUpperCase()).filter(Boolean));
  const mods = $derived(new Set(parts.filter((p) => MOD_IDS.has(p)).map((p) => (p === "CONTROL" ? "CTRL" : p === "LWIN" ? "WIN" : p))));
  const key = $derived(parts.filter((p) => !MOD_IDS.has(p)).join("+"));

  function build(m: Set<string>, k: string) {
    value = [...MODS.map((x) => x.id).filter((id) => m.has(id)), ...(k ? [k] : [])].join("+");
  }

  function toggle(id: string) {
    const m = new Set(mods);
    m.has(id) ? m.delete(id) : m.add(id);
    build(m, key);
  }

  const CODE_MAP: Record<string, string> = {
    ArrowLeft: "LEFT", ArrowRight: "RIGHT", ArrowUp: "UP", ArrowDown: "DOWN",
    Enter: "ENTER", NumpadEnter: "ENTER", Escape: "ESC", Tab: "TAB", Space: "SPACE", Backspace: "BACKSPACE",
    Delete: "DELETE", Insert: "INSERT", Home: "HOME", End: "END", PageUp: "PAGEUP", PageDown: "PAGEDOWN",
    PrintScreen: "PRINTSCREEN", Pause: "PAUSE", CapsLock: "CAPSLOCK", NumLock: "NUMLOCK", ScrollLock: "SCROLLLOCK",
    NumpadMultiply: "NUMMUL", NumpadAdd: "NUMADD", NumpadSubtract: "NUMSUB", NumpadDecimal: "NUMDOT", NumpadDivide: "NUMDIV",
    MediaPlayPause: "PLAYPAUSE", MediaTrackNext: "NEXT", MediaTrackPrevious: "PREV", MediaStop: "STOP",
    AudioVolumeMute: "MUTE", AudioVolumeUp: "VOLUP", AudioVolumeDown: "VOLDOWN",
  };

  function codeToKey(code: string): string | null {
    if (/^Key[A-Z]$/.test(code)) return code.slice(3);
    if (/^Digit\d$/.test(code)) return code.slice(5);
    if (/^Numpad\d$/.test(code)) return "NUM" + code.slice(6);
    if (/^F\d{1,2}$/.test(code)) return code;
    return CODE_MAP[code] ?? null;
  }

  function onKey(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (["ControlLeft", "ControlRight", "ShiftLeft", "ShiftRight", "AltLeft", "AltRight", "MetaLeft", "MetaRight"].includes(e.code)) return;
    if (e.code === "Escape" && !e.ctrlKey && !e.shiftKey && !e.altKey && key) {
      recording = false;
      return;
    }
    const k = codeToKey(e.code);
    if (!k) return;
    const m = new Set<string>();
    if (e.ctrlKey) m.add("CTRL");
    if (e.shiftKey) m.add("SHIFT");
    if (e.altKey) m.add("ALT");
    if (e.metaKey) m.add("WIN");
    for (const x of mods) if (x === "WIN") m.add(x); // Win est rarement capturable : on garde le choix manuel
    build(m, k);
    recording = false;
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="space-y-2.5">
  <div class="flex gap-1.5">
    {#each MODS as m}
      <button
        class="h-8 flex-1 rounded-lg border text-[12.5px] font-semibold transition
          {mods.has(m.id) ? 'border-accent/60 bg-accent/15 text-ink-100 shadow-[0_0_12px_-4px_rgb(124_92_255)]' : 'border-white/7 bg-ink-900 text-ink-400 hover:text-ink-200'}"
        onclick={() => toggle(m.id)}>{m.label}</button
      >
    {/each}
  </div>

  {#if manual}
    <input class="input font-mono uppercase" bind:value placeholder="CTRL+SHIFT+M" spellcheck="false" />
  {:else}
    <button
      class="flex h-12 w-full items-center justify-center gap-1.5 rounded-[10px] border border-dashed transition
        {recording ? 'border-accent bg-accent/10 shadow-[0_0_0_3px_rgb(124_92_255/0.15)]' : 'border-white/12 bg-ink-900 hover:border-white/25'}"
      onclick={() => (recording = !recording)}
      onblur={() => (recording = false)}
    >
      {#if recording}
        <span class="size-2 animate-pulse rounded-full bg-bad"></span>
        <span class="text-[12.5px] text-ink-200">Appuie sur la combinaison…</span>
      {:else if parts.length}
        {#each parts as p, i}
          {#if i > 0}<span class="text-[11px] text-ink-500">+</span>{/if}
          <span class="kbd">{p}</span>
        {/each}
      {:else}
        <span class="text-[12.5px] text-ink-400">Cliquer pour enregistrer une touche</span>
      {/if}
    </button>
  {/if}
  <button class="text-[11.5px] text-ink-400 underline-offset-2 hover:text-ink-200 hover:underline" onclick={() => (manual = !manual)}>
    {manual ? "Enregistrer au clavier" : "Saisir à la main (F13–F24, touches spéciales…)"}
  </button>
</div>
