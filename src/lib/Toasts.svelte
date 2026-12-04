<script lang="ts">
  import { app } from "./store.svelte";
  import CircleCheck from "@lucide/svelte/icons/circle-check";
  import TriangleAlert from "@lucide/svelte/icons/triangle-exclamation-point";
  import Info from "@lucide/svelte/icons/info";
</script>

<div class="pointer-events-none fixed right-5 bottom-5 z-50 flex flex-col items-end gap-2">
  {#each app.toasts as t (t.id)}
    <div class="panel animate-pop pointer-events-auto flex max-w-sm items-center gap-2.5 !bg-ink-800/95 px-4 py-3 text-[13px] backdrop-blur">
      {#if t.kind === "ok"}<CircleCheck size={16} class="shrink-0 text-ok" />{:else if t.kind === "error"}<TriangleAlert size={16} class="shrink-0 text-bad" />{:else}<Info size={16} class="shrink-0 text-accent-soft" />{/if}
      <span>{t.text}</span>
    </div>
  {/each}
</div>
