<script lang="ts">
  import { app } from "./store.svelte";
  import { api, isTauri, pickFile } from "./api";
  import ImagePlus from "@lucide/svelte/icons/image-plus";
  import X from "@lucide/svelte/icons/x";
  import Trash from "@lucide/svelte/icons/trash";

  let { value = $bindable() }: { value?: string } = $props();
  let open = $state(false);

  const norm = (v?: string) => (v ?? "").replace(/^icons[\\/]/, "");
  const current = $derived(app.icons.find((i) => i.name === norm(value)));

  async function importIcon() {
    const path = await pickFile([{ name: "Images", extensions: ["png", "jpg", "jpeg", "ico", "bmp", "webp"] }]);
    if (!path) return;
    try {
      const name = await api.importIcon(path);
      await app.refreshIcons();
      value = name;
      open = false;
    } catch (e) {
      app.toast("error", String(e));
    }
  }

  async function remove(name: string) {
    await api.deleteIcon(name);
    if (norm(value) === name) value = undefined;
    await app.refreshIcons();
  }
</script>

<div class="relative">
  <div class="flex items-center gap-2">
    <button class="flex h-10 flex-1 items-center gap-2.5 rounded-[10px] border border-white/7 bg-ink-900 px-2 text-left transition hover:border-white/15" onclick={() => (open = !open)}>
      <span class="grid size-7 place-items-center overflow-hidden rounded-md bg-white/5">
        {#if current}<img src={current.dataUrl} alt="" class="size-6 object-contain" />{:else}<ImagePlus size={14} class="text-ink-400" />{/if}
      </span>
      <span class="flex-1 truncate text-[13px] {current ? 'text-ink-100' : 'text-ink-400'}">{current ? current.name : value ? `${value} (introuvable)` : "Initiale du libellé"}</span>
    </button>
    {#if value}
      <button class="btn btn-ghost btn-icon" title="Retirer l'icône" onclick={() => (value = undefined)}><X size={15} /></button>
    {/if}
  </div>

  {#if open}
    <button class="fixed inset-0 z-10 cursor-default" aria-label="Fermer" onclick={() => (open = false)}></button>
    <div class="panel animate-pop absolute top-12 right-0 left-0 z-20 !bg-ink-800 p-3">
      <div class="grid max-h-56 grid-cols-6 gap-1.5 overflow-y-auto">
        {#each app.icons as ic (ic.name)}
          <div class="group relative">
            <button
              class="grid aspect-square w-full place-items-center rounded-lg border transition {norm(value) === ic.name ? 'border-accent bg-accent/15' : 'border-transparent bg-white/4 hover:bg-white/8'}"
              title={ic.name}
              onclick={() => { value = ic.name; open = false; }}
            >
              <img src={ic.dataUrl} alt={ic.name} class="size-7 object-contain" />
            </button>
            <button class="absolute -top-1 -right-1 hidden size-5 place-items-center rounded-full bg-ink-600 text-ink-200 group-hover:grid hover:bg-bad" title="Supprimer" onclick={() => remove(ic.name)}>
              <Trash size={10} />
            </button>
          </div>
        {:else}
          <div class="col-span-6 py-4 text-center text-[12px] text-ink-400">Aucune icône pour l'instant</div>
        {/each}
      </div>
      <button class="btn mt-3 w-full" onclick={importIcon} disabled={!isTauri}>
        <ImagePlus size={15} /> Importer une image…
      </button>
      <p class="mt-2 text-[11px] leading-snug text-ink-500">PNG carré de préférence. L'image est copiée dans le dossier de FlipDeck et réduite à 96 px.</p>
    </div>
  {/if}
</div>
