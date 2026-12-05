import { updates } from "./updates.svelte";
import { api, on, type AudioSnapshot, type Deck, type DeckConfig, type DiscordSnapshot, type IconInfo, type LogLine, type StatusPayload, type Page } from "./api";

export type View = "deck" | "discord" | "settings" | "logs";

export interface Toast {
  id: number;
  kind: "ok" | "error" | "info";
  text: string;
}

function uid() {
  return Math.random().toString(16).slice(2, 12);
}

class AppState {
  config = $state<DeckConfig | null>(null);
  status = $state<StatusPayload | null>(null);
  discord = $state<DiscordSnapshot | null>(null);
  audio = $state<AudioSnapshot | null>(null);
  icons = $state<IconInfo[]>([]);
  logs = $state<LogLine[]>([]);
  toasts = $state<Toast[]>([]);

  /** Incrémenté à chaque nouvelle mesure système (pour rafraîchir l'aperçu). */
  metricsTick = $state(0);
  view = $state<View>("deck");
  deckIndex = $state(0);
  pageIndex = $state(0);
  selectedRow = $state<number | null>(0);
  saveState = $state<"saved" | "pending" | "saving" | "error">("saved");

  #suppress = true; // ignore la prochaine modification (chargement / rechargement externe)
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** Le deck (FIP) en cours d'édition. */
  get deck(): Deck | undefined {
    const d = this.config?.decks;
    if (!d || d.length === 0) return undefined;
    return d[Math.min(this.deckIndex, d.length - 1)];
  }

  get page(): Page | undefined {
    const d = this.deck;
    if (!d || d.pages.length === 0) return undefined;
    return d.pages[Math.min(this.pageIndex, d.pages.length - 1)];
  }

  /** Pages affichées en ce moment sur le FIP du deck courant. */
  get livePages(): Set<number> {
    const id = this.deck?.id;
    return new Set(this.status?.engine.panels.filter((p) => p.deck === id).map((p) => p.page) ?? []);
  }

  isConnected(deckId: string): boolean {
    return this.status?.engine.panels.some((p) => p.deck === deckId) ?? false;
  }

  selectDeck(i: number) {
    if (i === this.deckIndex) return;
    this.deckIndex = i;
    this.pageIndex = 0;
    this.selectedRow = 0;
  }

  async init() {
    const [config, status, logs, icons] = await Promise.all([api.getConfig(), api.getStatus(), api.getLogs(), api.listIcons()]);
    this.#suppress = true;
    this.config = config;
    this.status = status;
    this.discord = status.discord;
    this.audio = status.audio;
    this.logs = logs ?? [];
    this.icons = icons ?? [];

    on<StatusPayload["engine"]>("status", (e) => {
      if (this.status) this.status.engine = e;
    });
    on<DiscordSnapshot>("discord", (d) => (this.discord = d));
    on<AudioSnapshot>("audio", (a) => (this.audio = a));
    on<null>("metrics", () => {
      if (this.page?.buttons.some((b) => b.metric)) this.metricsTick++;
    });
    on<LogLine>("log", (l) => {
      this.logs.push(l);
      if (this.logs.length > 800) this.logs.splice(0, this.logs.length - 800);
    });
    // Association d'un FIP à un deck par le moteur : on reprend la config sans prévenir.
    on<DeckConfig>("config-updated", (c) => {
      const id = this.deck?.id;
      this.#suppress = true;
      this.config = c;
      const i = c.decks.findIndex((d) => d.id === id);
      this.deckIndex = i >= 0 ? i : 0;
    });
    on<DeckConfig>("config-reloaded", (c) => {
      this.#suppress = true;
      this.config = c;
      this.toast("info", "config.json modifié sur le disque : rechargé");
    });
    on<string>("config-error", (e) => this.toast("error", `config.json invalide : ${e}`));

    updates.start(() => this.config?.updates?.mode ?? "ask");

    // Enregistrement automatique, 450 ms après la dernière modification.
    $effect.root(() => {
      $effect(() => {
        const snap = $state.snapshot(this.config);
        if (!snap) return;
        if (this.#suppress) {
          this.#suppress = false;
          return;
        }
        this.saveState = "pending";
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.save(snap as DeckConfig), 450);
      });
    });
  }

  async save(snap: DeckConfig) {
    this.saveState = "saving";
    try {
      await api.saveConfig(snap);
      this.saveState = "saved";
    } catch (e) {
      this.saveState = "error";
      this.toast("error", `Enregistrement impossible : ${e}`);
    }
  }

  replaceConfig(c: DeckConfig) {
    this.#suppress = true;
    this.config = c;
    this.deckIndex = Math.min(this.deckIndex, c.decks.length - 1);
    this.pageIndex = Math.min(this.pageIndex, c.decks[this.deckIndex].pages.length - 1);
  }

  async refreshIcons() {
    this.icons = await api.listIcons();
  }

  toast(kind: Toast["kind"], text: string) {
    const id = Date.now() + Math.random();
    this.toasts.push({ id, kind, text });
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), kind === "error" ? 6000 : 3200);
  }

  // ───── Pages ─────

  /** Page « Système » : une information par ligne (CPU, RAM, GPU, VRAM, réseau, heure). */
  addSystemPage(metrics: string[]) {
    const deck = this.deck;
    if (!deck) return;
    deck.pages.push({ id: uid(), name: "Système", type: "buttons", buttons: metrics.map((m) => ({ metric: m })) });
    this.pageIndex = deck.pages.length - 1;
    this.selectedRow = 0;
  }

  addPage(type: Page["type"]) {
    const deck = this.deck;
    if (!deck) return;
    const n = deck.pages.length + 1;
    const buttons = Array.from({ length: 6 }, () => ({}));
    if (type === "discord") {
      buttons[4] = { label: "Mon micro", color: "#F23F43", action: { type: "discord", command: "mute" } };
      buttons[5] = { label: "Page suivante", color: "#6E7480", action: { type: "page", target: "next" } };
    }
    if (type === "audio") {
      buttons[5] = { label: "Sortie suivante", color: "#3B9CFF", action: { type: "audio", command: "next" } };
    }
    const name = type === "discord" ? "Discord" : type === "audio" ? "Son" : `Page ${n}`;
    deck.pages.push({ id: uid(), name, type, buttons });
    this.pageIndex = deck.pages.length - 1;
    this.selectedRow = type === "discord" ? 4 : 0;
  }

  duplicatePage(i: number) {
    const deck = this.deck;
    if (!deck) return;
    const p = $state.snapshot(deck.pages[i]) as Page;
    deck.pages.splice(i + 1, 0, { ...p, id: uid(), name: `${p.name} (copie)` });
    this.pageIndex = i + 1;
  }

  deletePage(i: number) {
    const deck = this.deck;
    if (!deck || deck.pages.length <= 1) return;
    deck.pages.splice(i, 1);
    this.pageIndex = Math.max(0, Math.min(this.pageIndex, deck.pages.length - 1));
  }

  movePage(from: number, to: number) {
    const deck = this.deck;
    if (!deck || from === to) return;
    const [p] = deck.pages.splice(from, 1);
    deck.pages.splice(to, 0, p);
    this.pageIndex = to;
  }

  // ───── Decks (un par FIP) ─────

  addDeck() {
    if (!this.config) return;
    const n = this.config.decks.length + 1;
    const knobs = $state.snapshot(this.deck?.knobs) ?? {
      left: { clockwise: { type: "page", target: "next" }, counterClockwise: { type: "page", target: "prev" } },
      right: { clockwise: { type: "media", media: "volup" }, counterClockwise: { type: "media", media: "voldown" } },
    };
    this.config.decks.push({
      id: uid(),
      name: `FIP ${n}`,
      pages: [{ id: uid(), name: "Page 1", type: "buttons", buttons: Array.from({ length: 6 }, () => ({})) }],
      knobs: knobs as Deck["knobs"],
    });
    this.selectDeck(this.config.decks.length - 1);
  }

  deleteDeck(i: number) {
    if (!this.config || this.config.decks.length <= 1) return;
    this.config.decks.splice(i, 1);
    this.deckIndex = Math.min(this.deckIndex, this.config.decks.length - 1);
    this.pageIndex = 0;
  }

  /** Associe un FIP (numéro de série) à un deck ; le deck qui l'avait récupère l'ancien FIP. */
  assignSerial(deckIndex: number, serial: string | undefined) {
    const decks = this.config?.decks;
    if (!decks) return;
    const previous = decks[deckIndex].serial;
    const other = decks.find((d, i) => i !== deckIndex && serial && d.serial === serial);
    if (other) other.serial = previous;
    decks[deckIndex].serial = serial;
  }

  // ───── Boutons ─────

  swapRows(a: number, b: number) {
    const p = this.page;
    if (!p || b < 0 || b > 5) return;
    [p.buttons[a], p.buttons[b]] = [p.buttons[b], p.buttons[a]];
    this.selectedRow = b;
  }
}

export const app = new AppState();

export const ACCENTS = ["#7C5CFF", "#3B9CFF", "#00B3A4", "#1DB954", "#F5A524", "#F97316", "#F2555A", "#E879F9", "#A0A6B0", "#6E7480"];
