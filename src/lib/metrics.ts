// Informations système qu'une ligne du FIP peut afficher (mesurées par le backend).
import Cpu from "@lucide/svelte/icons/cpu";
import MemoryStick from "@lucide/svelte/icons/memory-stick";
import Gpu from "@lucide/svelte/icons/gpu";
import Microchip from "@lucide/svelte/icons/microchip";
import ArrowDownUp from "@lucide/svelte/icons/arrow-down-up";
import HardDrive from "@lucide/svelte/icons/hard-drive";
import Clock from "@lucide/svelte/icons/clock";

export const METRICS = [
  { id: "cpu", label: "CPU", hint: "Utilisation du processeur", icon: Cpu },
  { id: "ram", label: "RAM", hint: "Mémoire utilisée / totale", icon: MemoryStick },
  { id: "gpu", label: "GPU", hint: "Utilisation de la carte graphique", icon: Gpu },
  { id: "vram", label: "VRAM", hint: "Mémoire vidéo utilisée / totale", icon: Microchip },
  { id: "net", label: "Réseau", hint: "Débit descendant et montant", icon: ArrowDownUp },
  { id: "disk", label: "Disque", hint: "Espace libre du disque système", icon: HardDrive },
  { id: "clock", label: "Heure", hint: "Heure et date", icon: Clock },
] as const;

export const SYSTEM_PAGE_METRICS = ["cpu", "ram", "gpu", "vram", "net", "clock"];

export function metricLabel(id?: string) {
  return METRICS.find((m) => m.id === id)?.label ?? "Info";
}
