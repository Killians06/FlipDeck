<script lang="ts">
  import Keyboard from "@lucide/svelte/icons/keyboard";
  import AudioLines from "@lucide/svelte/icons/audio-lines";
  import Rocket from "@lucide/svelte/icons/rocket";
  import Globe from "@lucide/svelte/icons/globe";
  import Type from "@lucide/svelte/icons/type";
  import Layers from "@lucide/svelte/icons/layers";
  import Workflow from "@lucide/svelte/icons/workflow";
  import Headphones from "@lucide/svelte/icons/headphones";
  import Square from "@lucide/svelte/icons/square";
  import Speaker from "@lucide/svelte/icons/speaker";
  import type { ActionType } from "./api";

  let { type, size = 16, class: cls = "" }: { type?: ActionType | null; size?: number; class?: string } = $props();
  const map = { keys: Keyboard, media: AudioLines, run: Rocket, url: Globe, text: Type, page: Layers, multi: Workflow, discord: Headphones, audio: Speaker };
  const Icon = $derived(type ? map[type] : Square);
</script>

<Icon {size} class={cls} strokeWidth={1.9} />
