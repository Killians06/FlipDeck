import { updates } from "./updates.svelte";
import { api, on, type DeckConfig, type DiscordSnapshot, type IconInfo, type LogLine, type StatusPayload, type Page } from "./api";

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
  icons = $state<IconInfo[]>([]);
  logs = $state<LogLine[]>([]);
  toasts = $state<Toast[]>([]);

  view = $state<View>("deck");
  pageIndex = $state(0);
  selectedRow = $state<number | null>(0);
  saveState = $state<"saved" | "pending" | "saving" | "error">("saved");

  #suppress = true; // ignore la prochaine modification (chargement / rechargement externe)
  #timer: ReturnType<typeof setTimeout> | undefined;

  get page(): Page | undefined {
    const c = this.config;
    if (!c || c.pages.length === 0) return undefined;
    return c.pages[Math.min(this.pageIndex, c.pages.length - 1)];
  }

  get livePages(): Set<number> {
    return new Set(this.status?.engine.panels.map((p) => p.page) ?? []);
  }

  async init() {
    const [config, status, logs, icons] = await Promise.all([api.getConfig(), api.getStatus(), api.getLogs(), api.listIcons()]);
    this.#suppress = true;
    this.config = config;
    this.status = status;
    this.discord = status.discord;
    this.logs = logs ?? [];
    this.icons = icons ?? [];

    on<StatusPayload["engine"]>("status", (e) => {
      if (this.status) this.status.engine = e;
    });
    on<DiscordSnapshot>("discord", (d) => (this.discord = d));
    on<LogLine>("log", (l) => {
      this.logs.push(l);
      if (this.logs.length > 800) this.logs.splice(0, this.logs.length - 800);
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
    this.pageIndex = Math.min(this.pageIndex, c.pages.length - 1);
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

  addPage(type: Page["type"]) {
    if (!this.config) return;
    const n = this.config.pages.length + 1;
    const buttons = Array.from({ length: 6 }, () => ({}));
    if (type === "discord") {
      buttons[4] = { label: "Mon micro", color: "#F23F43", action: { type: "discord", command: "mute" } };
      buttons[5] = { label: "Page suivante", color: "#6E7480", action: { type: "page", target: "next" } };
    }
    this.config.pages.push({ id: uid(), name: type === "discord" ? "Discord" : `Page ${n}`, type, buttons });
    this.pageIndex = this.config.pages.length - 1;
    this.selectedRow = type === "discord" ? 4 : 0;
  }

  duplicatePage(i: number) {
    if (!this.config) return;
    const p = $state.snapshot(this.config.pages[i]) as Page;
    this.config.pages.splice(i + 1, 0, { ...p, id: uid(), name: `${p.name} (copie)` });
    this.pageIndex = i + 1;
  }

  deletePage(i: number) {
    if (!this.config || this.config.pages.length <= 1) return;
    this.config.pages.splice(i, 1);
    this.pageIndex = Math.max(0, Math.min(this.pageIndex, this.config.pages.length - 1));
  }

  movePage(from: number, to: number) {
    if (!this.config || from === to) return;
    const [p] = this.config.pages.splice(from, 1);
    this.config.pages.splice(to, 0, p);
    this.pageIndex = to;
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
