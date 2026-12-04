<script lang="ts">
  import { app } from "./store.svelte";
  import { api } from "./api";
  import Mic from "@lucide/svelte/icons/mic";
  import MicOff from "@lucide/svelte/icons/mic-off";
  import Headphones from "@lucide/svelte/icons/headphones";
  import HeadphoneOff from "@lucide/svelte/icons/headphone-off";
  import Volume2 from "@lucide/svelte/icons/volume-2";
  import ExternalLink from "@lucide/svelte/icons/external-link";
  import KeyRound from "@lucide/svelte/icons/key-round";
  import Eye from "@lucide/svelte/icons/eye";
  import EyeOff from "@lucide/svelte/icons/eye-off";

  const d = $derived(app.discord);
  const cfg = $derived(app.config?.discord);
  let showSecret = $state(false);

  const STATUS: Record<string, { text: string; color: string }> = {
    disabled: { text: "Non configuré", color: "bg-ink-500" },
    connecting: { text: "Connexion…", color: "bg-warn" },
    notRunning: { text: "Discord n'est pas lancé", color: "bg-warn" },
    authorizing: { text: "Autorisation en attente dans Discord", color: "bg-warn" },
    error: { text: "Erreur", color: "bg-bad" },
    ready: { text: "Connecté", color: "bg-ok" },
  };
  const st = $derived(STATUS[d?.status ?? "disabled"]);

  const timers = new Map<string, ReturnType<typeof setTimeout>>();
  function setVolume(id: string, v: number) {
    const m = d?.members.find((x) => x.id === id);
    if (m) m.volume = v;
    clearTimeout(timers.get(id));
    timers.set(id, setTimeout(() => api.discordSetVolume(id, v), 60));
  }
</script>

<div class="flex-1 overflow-y-auto">
  <div class="mx-auto grid max-w-[1100px] grid-cols-[1fr_400px] gap-6 p-8">
    <!-- Salon vocal -->
    <section class="space-y-5">
      <div>
        <h1 class="text-[22px] font-semibold tracking-tight">Discord</h1>
        <p class="mt-1 text-[13px] text-ink-400">Le salon vocal en direct, tel que la page Discord du FIP le pilote.</p>
      </div>

      <div class="panel flex items-center gap-4 p-5">
        <div class="relative grid size-12 place-items-center rounded-2xl bg-gradient-to-br from-[#6d78ff] to-blurple shadow-[0_8px_24px_-8px_#5865f2]">
          <Headphones size={22} class="text-white" />
          <span class="absolute -right-0.5 -bottom-0.5 size-3.5 rounded-full border-[3px] border-ink-900 {st.color}"></span>
        </div>
        <div class="min-w-0 flex-1">
          <div class="text-[15px] font-semibold">{d?.status === "ready" ? (d.userName ?? "Connecté") : st.text}</div>
          <div class="truncate text-[12.5px] text-ink-400">
            {#if d?.status === "ready"}
              {d.channelName ? `Dans « ${d.channelName} » · ${d.members.length} autre${d.members.length > 1 ? "s" : ""}` : "Pas dans un salon vocal"}
            {:else}
              {d?.message ?? "Renseigne l'application Discord à droite"}
            {/if}
          </div>
        </div>
        {#if d?.status === "ready"}
          <button class="btn {d.selfMute ? '!border-bad/40 !bg-bad/15 !text-[#fecaca]' : ''}" onclick={() => api.discordToggle("mute")}>
            {#if d.selfMute}<MicOff size={15} /> Micro coupé{:else}<Mic size={15} /> Micro{/if}
          </button>
          <button class="btn {d.selfDeaf ? '!border-bad/40 !bg-bad/15 !text-[#fecaca]' : ''}" onclick={() => api.discordToggle("deaf")}>
            {#if d.selfDeaf}<HeadphoneOff size={15} /> Sourdine{:else}<Headphones size={15} /> Son{/if}
          </button>
        {/if}
      </div>

      <div class="panel divide-y divide-white/5">
        {#each d?.members ?? [] as m (m.id)}
          <div class="flex items-center gap-4 px-5 py-3.5">
            <div class="relative grid size-10 shrink-0 place-items-center rounded-full bg-blurple/25 text-[14px] font-semibold text-[#c3c8ff] {m.speaking ? 'ring-2 ring-ok ring-offset-2 ring-offset-ink-900' : ''}">
              {m.name.slice(0, 1).toUpperCase()}
              {#if m.selfMute}<span class="absolute -right-0.5 -bottom-0.5 grid size-4 place-items-center rounded-full border-2 border-ink-900 bg-bad"><MicOff size={8} class="text-white" strokeWidth={3} /></span>{/if}
            </div>
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-2">
                <span class="truncate text-[13.5px] font-medium">{m.name}</span>
                {#if m.speaking}<span class="text-[10.5px] font-semibold text-ok">parle</span>{/if}
              </div>
              <div class="mt-1.5 flex items-center gap-3">
                <Volume2 size={14} class="shrink-0 text-ink-400" />
                <input
                  type="range" min="0" max="200" step={cfg?.volumeStep ?? 5} value={m.volume}
                  class="flex-1 cursor-pointer"
                  style="--fill: {m.volume / 2}%"
                  oninput={(e) => setVolume(m.id, +(e.currentTarget as HTMLInputElement).value)}
                />
                <span class="w-11 text-right font-mono text-[12px] tabular-nums {m.localMute ? 'text-bad' : 'text-ink-300'}">{m.localMute ? "muet" : `${m.volume}%`}</span>
              </div>
            </div>
            <button class="btn btn-icon {m.localMute ? '!border-bad/40 !bg-bad/15 !text-[#fecaca]' : ''}" title={m.localMute ? "Rétablir" : "Couper pour moi"} onclick={() => api.discordToggleUserMute(m.id)}>
              {#if m.localMute}<MicOff size={15} />{:else}<Mic size={15} />{/if}
            </button>
          </div>
        {:else}
          <div class="px-5 py-12 text-center text-[13px] text-ink-400">
            {d?.status === "ready" ? "Personne d'autre dans le salon pour l'instant." : "Les membres de ton salon vocal apparaîtront ici."}
          </div>
        {/each}
      </div>
    </section>

    <!-- Configuration -->
    {#if cfg}
      <section class="panel h-fit space-y-5 p-6">
        <div class="flex items-center gap-2.5">
          <KeyRound size={16} class="text-accent-soft" />
          <h2 class="text-[15px] font-semibold">Application Discord</h2>
        </div>

        <ol class="space-y-2.5 text-[12.5px] leading-relaxed text-ink-300">
          <li class="flex gap-2.5"><span class="grid size-5 shrink-0 place-items-center rounded-full bg-white/6 text-[10.5px] font-bold">1</span>
            <span>Crée une application sur le portail développeur
              <button class="inline-flex items-center gap-1 text-accent-soft hover:underline" onclick={() => api.openUrl("https://discord.com/developers/applications")}>discord.com/developers <ExternalLink size={11} /></button>
            </span></li>
          <li class="flex gap-2.5"><span class="grid size-5 shrink-0 place-items-center rounded-full bg-white/6 text-[10.5px] font-bold">2</span><span>Copie l'<b class="text-ink-100">Application ID</b> (General Information).</span></li>
          <li class="flex gap-2.5"><span class="grid size-5 shrink-0 place-items-center rounded-full bg-white/6 text-[10.5px] font-bold">3</span><span>Onglet OAuth2 : <b class="text-ink-100">Reset Secret</b>, puis ajoute <span class="font-mono text-ink-100">http://localhost</span> dans Redirects.</span></li>
          <li class="flex gap-2.5"><span class="grid size-5 shrink-0 place-items-center rounded-full bg-white/6 text-[10.5px] font-bold">4</span><span>Colle les deux ci-dessous, puis clique sur <b class="text-ink-100">Autoriser</b> dans Discord.</span></li>
        </ol>

        <div>
          <span class="label">Client ID</span>
          <input class="input font-mono text-[12.5px]" bind:value={cfg.clientId} placeholder="123456789012345678" spellcheck="false" />
        </div>
        <div>
          <span class="label">Client Secret</span>
          <div class="relative">
            <input class="input pr-10 font-mono text-[12.5px]" type={showSecret ? "text" : "password"} bind:value={cfg.clientSecret} placeholder="••••••••" spellcheck="false" />
            <button class="absolute top-1/2 right-2 -translate-y-1/2 text-ink-400 hover:text-ink-100" onclick={() => (showSecret = !showSecret)} title="Afficher">
              {#if showSecret}<EyeOff size={15} />{:else}<Eye size={15} />{/if}
            </button>
          </div>
        </div>
        <div class="grid grid-cols-[1fr_110px] gap-3">
          <div>
            <span class="label">Redirect URI</span>
            <input class="input font-mono text-[12.5px]" bind:value={cfg.redirectUri} spellcheck="false" />
          </div>
          <div>
            <span class="label">Pas (molette)</span>
            <div class="relative">
              <input class="input pr-7 text-right" type="number" min="1" max="50" bind:value={cfg.volumeStep} />
              <span class="absolute top-1/2 right-3 -translate-y-1/2 text-[12px] text-ink-400">%</span>
            </div>
          </div>
        </div>

        <div class="rounded-lg bg-white/3 p-3 text-[11.5px] leading-relaxed text-ink-400">
          Le secret et le jeton restent sur ton PC. Il faut le client Discord pour PC (pas la version navigateur), et une seule appli à la fois peut piloter la voix.
        </div>

        <button class="btn w-full" onclick={() => { api.discordResetAuth(); app.toast("info", "Autorisation réinitialisée"); }}>Réinitialiser l'autorisation</button>
      </section>
    {/if}
  </div>
</div>
