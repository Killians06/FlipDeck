import type { Action, ActionType, Deck } from "./api";
import { app } from "./store.svelte";

export const ACTION_TYPES: { type: ActionType; label: string; hint: string }[] = [
  { type: "keys", label: "Raccourci", hint: "Combinaison de touches" },
  { type: "media", label: "Média", hint: "Lecture, volume…" },
  { type: "run", label: "Lancer", hint: "Programme, fichier, dossier" },
  { type: "url", label: "Lien", hint: "Ouvre une adresse web" },
  { type: "text", label: "Texte", hint: "Tape un texte" },
  { type: "page", label: "Page", hint: "Navigation entre pages" },
  { type: "multi", label: "Macro", hint: "Suite d'actions" },
  { type: "discord", label: "Discord", hint: "Micro, sourdine…" },
  { type: "audio", label: "Son", hint: "Changer de sortie audio" },
];

export const MEDIA = [
  { value: "playpause", label: "Lecture / Pause" },
  { value: "next", label: "Piste suivante" },
  { value: "prev", label: "Piste précédente" },
  { value: "stop", label: "Stop" },
  { value: "mute", label: "Muet" },
  { value: "volup", label: "Volume +" },
  { value: "voldown", label: "Volume −" },
];

export const DISCORD_CMDS = [
  { value: "mute", label: "Couper / rétablir mon micro" },
  { value: "deaf", label: "Mode sourdine" },
  { value: "muteuser", label: "Couper la personne sélectionnée" },
];

export function defaultAction(type: ActionType): Action {
  switch (type) {
    case "keys": return { type, keys: "" };
    case "media": return { type, media: "playpause" };
    case "run": return { type, path: "", args: "" };
    case "url": return { type, url: "https://" };
    case "text": return { type, text: "" };
    case "page": return { type, target: "next" };
    case "multi": return { type, delayMs: 100, steps: [] };
    case "discord": return { type, command: "mute" };
    case "audio": return { type, command: "toggle", devices: [] };
  }
}

/** Résumé d'une action. `decks` permet de nommer le FIP visé par une action Page. */
export function describe(a: Action | null | undefined, decks?: Deck[]): string {
  if (!a) return "Aucune action";
  switch (a.type) {
    case "keys": return a.keys || "Raccourci vide";
    case "media": return MEDIA.find((m) => m.value === a.media)?.label ?? a.media;
    case "run": return a.path ? a.path.split(/[\\/]/).pop()! : "Programme";
    case "url": return a.url.replace(/^https?:\/\//, "");
    case "text": return a.text ? `« ${a.text.split("\n")[0]} »` : "Texte vide";
    case "page": {
      const what = a.target === "next" ? "Page suivante" : a.target === "prev" ? "Page précédente" : `Page ${a.target}`;
      if (!a.deck) return what;
      if (a.deck === "all") return `${what} · tous les FIP`;
      return `${what} · ${decks?.find((d) => d.id === a.deck)?.name ?? "FIP supprimé"}`;
    }
    case "multi": return `${a.steps.length} étape${a.steps.length > 1 ? "s" : ""}`;
    case "discord": return DISCORD_CMDS.find((d) => d.value === a.command)?.label ?? a.command;
    case "audio": {
      const name = (id?: string) => app.audio?.devices.find((d) => d.id === id)?.name ?? "sortie débranchée";
      if (a.command === "next") return "Sortie audio suivante";
      if (a.command === "set") return a.devices?.[0] ? `Sortie : ${name(a.devices[0])}` : "Sortie à choisir";
      const list = a.devices ?? [];
      return list.length ? `Bascule : ${list.map(name).join(" ⇄ ")}` : "Bascule à configurer";
    }
  }
}
