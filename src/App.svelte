<script lang="ts">
  import { onMount } from "svelte";
  import { app } from "./lib/store.svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import DeckView from "./lib/DeckView.svelte";
  import DiscordView from "./lib/DiscordView.svelte";
  import SettingsView from "./lib/SettingsView.svelte";
  import LogsView from "./lib/LogsView.svelte";
  import Toasts from "./lib/Toasts.svelte";

  let error = $state<string | null>(null);
  onMount(() => {
    app.init().catch((e) => (error = String(e)));
  });
</script>

<div class="flex h-screen flex-col">
  <TitleBar />
  {#if error}
    <div class="grid flex-1 place-items-center text-bad">{error}</div>
  {:else if app.config}
    <div class="flex min-h-0 flex-1">
      <Sidebar />
      <main class="flex min-w-0 flex-1">
        {#if app.view === "deck"}
          <DeckView />
        {:else if app.view === "discord"}
          <DiscordView />
        {:else if app.view === "settings"}
          <SettingsView />
        {:else}
          <LogsView />
        {/if}
      </main>
    </div>
  {:else}
    <div class="grid flex-1 place-items-center"><div class="size-6 animate-spin rounded-full border-2 border-accent border-t-transparent"></div></div>
  {/if}
</div>
<Toasts />
