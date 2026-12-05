// Pont vers le backend Rust (commandes Tauri) + simulation hors Tauri pour le dev web.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Action =
  | { type: "keys"; keys: string }
  | { type: "media"; media: string }
  | { type: "run"; path: string; args?: string }
  | { type: "url"; url: string }
  | { type: "text"; text: string }
  | { type: "page"; target: string; deck?: string }
  | { type: "multi"; delayMs?: number; steps: Action[] }
  | { type: "discord"; command: string }
  | { type: "audio"; command: "toggle" | "set" | "next"; devices?: string[] };

export type ActionType = Action["type"];

export interface Button {
  label?: string;
  icon?: string;
  color?: string;
  action?: Action;
  /** Information système affichée à la place du libellé. */
  metric?: string;
}

export interface Page {
  id: string;
  name: string;
  type: "buttons" | "discord" | "audio";
  buttons: Button[];
}

export interface Knob {
  clockwise?: Action | null;
  counterClockwise?: Action | null;
}

/** Les pages et molettes d'un FIP, reconnu par son numéro de série. */
export interface Deck {
  id: string;
  name: string;
  serial?: string;
  pages: Page[];
  knobs: { left: Knob; right: Knob };
}

export interface DeckConfig {
  decks: Deck[];
  discord: { clientId: string; clientSecret: string; redirectUri: string; volumeStep: number };
  display: { accent: string; showStrip: boolean; arrows?: "pages" | "pages-inverted" | "system" };
  updates?: { mode: "auto" | "ask" | "off" };
}

export interface VoiceMember {
  id: string;
  name: string;
  volume: number;
  localMute: boolean;
  selfMute: boolean;
  speaking: boolean;
}

export type DiscordStatus = "disabled" | "connecting" | "notRunning" | "authorizing" | "error" | "ready";

export interface DiscordSnapshot {
  status: DiscordStatus;
  message: string | null;
  userName: string | null;
  channelName: string | null;
  members: VoiceMember[];
  selfMute: boolean;
  selfDeaf: boolean;
}

export interface EngineStatus {
  driver: "starting" | "ok" | "missing" | "error" | "unsupported" | "";
  driverMessage: string | null;
  panels: { id: string; serial: string; deck: string; page: number }[];
}

export interface AudioDevice {
  id: string;
  name: string;
  detail: string;
  kind: "speakers" | "headphones" | "headset" | "hdmi" | "spdif" | "other";
  isDefault: boolean;
}

export interface AudioSnapshot {
  available: boolean;
  devices: AudioDevice[];
  volume: number | null;
  muted: boolean;
}

export interface StatusPayload {
  engine: EngineStatus;
  discord: DiscordSnapshot;
  audio: AudioSnapshot;
  configDir: string;
  version: string;
}

export interface LogLine {
  time: string;
  level: string;
  message: string;
}

export interface IconInfo {
  name: string;
  dataUrl: string;
}

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// ───────────── Simulation (navigateur seul) ─────────────

const mock = {
  config: null as DeckConfig | null,
  audio: {
    available: true,
    volume: 0.62,
    muted: false,
    devices: [
      { id: "spk", name: "Haut-parleurs", detail: "Realtek(R) Audio", kind: "speakers", isDefault: false },
      { id: "hs", name: "Casque", detail: "SteelSeries Arctis 7", kind: "headset", isDefault: true },
      { id: "tv", name: "LG TV", detail: "NVIDIA High Definition Audio", kind: "hdmi", isDefault: false },
      { id: "ep", name: "Écouteurs", detail: "AirPods Pro", kind: "headphones", isDefault: false },
    ],
  } as AudioSnapshot,
  discord: {
    status: "ready",
    message: null,
    userName: "Pilote",
    channelName: "le Bar",
    selfMute: false,
    selfDeaf: false,
    members: [
      { id: "1", name: "Alice", volume: 100, localMute: false, selfMute: false, speaking: false },
      { id: "2", name: "Bob le bricoleur", volume: 140, localMute: false, selfMute: false, speaking: true },
      { id: "3", name: "Chloé", volume: 60, localMute: false, selfMute: true, speaking: false },
      { id: "4", name: "Damien", volume: 100, localMute: false, selfMute: false, speaking: false },
    ],
  } as DiscordSnapshot,
};

async function mockInvoke(cmd: string, args: Record<string, any> = {}): Promise<any> {
  switch (cmd) {
    case "get_config":
      if (!mock.config) {
        const c: DeckConfig = await (await fetch("/__mock/config.json")).json();
        c.decks[0].serial = "FIP-A1";
        const second = structuredClone(c.decks[0]);
        second.id = "fip2";
        second.name = "Cockpit";
        second.serial = "FIP-B2";
        second.pages = second.pages.slice(2);
        c.decks.push(second);
        c.decks.forEach((d) =>
          d.pages.forEach((p, i) => {
            p.id ||= `${d.id}-p${i}`;
            p.type ||= "buttons";
            while (p.buttons.length < 6) p.buttons.push({});
          }),
        );
        mock.config = c;
      }
      return structuredClone(mock.config);
    case "save_config":
      mock.config = structuredClone(args.config);
      return args.config;
    case "get_status":
      return {
        engine: {
          driver: "ok",
          driverMessage: null,
          panels: [
            { id: "1C98253A2F0", serial: "FIP-A1", deck: "fip1", page: 0 },
            { id: "1C98253B5E0", serial: "FIP-B2", deck: "fip2", page: 1 },
          ],
        },
        discord: mock.discord,
        audio: mock.audio,
        configDir: "C:\\Users\\pilote\\AppData\\Roaming\\fr.killians.flipdeck",
        version: "0.1.0",
      } satisfies StatusPayload;
    case "render_preview":
      if (args.config?.decks?.find((d: Deck) => d.id === args.deck)?.pages[args.page]?.type === "audio") return "/__mock/son.png";
      if (args.config?.decks?.find((d: Deck) => d.id === args.deck)?.pages[args.page]?.buttons.some((b: Button) => b.metric))
        return "/__mock/system.png";
      return `/__mock/page${args.page + (args.deck === "fip2" ? 2 : 0)}.png`;
    case "get_logs":
      return [
        { time: "21:30:57.865", level: "INFO", message: "DirectOutput_Initialize -> 0x00000000" },
        { time: "21:30:57.868", level: "INFO", message: "Type du périphérique 0x1C98253A2F0 : 3e083cd8-6a37-4a58-80a8-3d6a2c07513e" },
        { time: "21:30:57.980", level: "INFO", message: "FIP ajouté (0x1C98253A2F0)" },
        { time: "21:30:58.176", level: "INFO", message: "Discord : authentifié en tant que Pilote" },
        { time: "21:30:58.186", level: "INFO", message: "Discord : salon « le Bar », 4 autre(s) membre(s)" },
        { time: "21:36:05.942", level: "WARN", message: "SetImage -> 0xFF040001" },
      ];
    case "list_icons":
      return [];
    default:
      return null;
  }
}

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return isTauri ? invoke<T>(cmd, args) : mockInvoke(cmd, args);
}

export function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  if (!isTauri) return Promise.resolve(() => {});
  return listen<T>(event, (e) => cb(e.payload));
}

export const api = {
  getConfig: () => call<DeckConfig>("get_config"),
  saveConfig: (config: DeckConfig) => call<DeckConfig>("save_config", { config }),
  resetConfig: () => call<DeckConfig>("reset_config"),
  importConfig: (path: string) => call<DeckConfig>("import_config", { path }),
  exportConfig: (path: string) => call<void>("export_config", { path }),
  getStatus: () => call<StatusPayload>("get_status"),
  renderPreview: (config: DeckConfig, deck: string, page: number, highlight: number | null, pressed: number | null = null) =>
    call<string>("render_preview", { config, deck, page, highlight, pressed }),
  testAction: (action: Action) => call<void>("test_action", { action }),
  showPage: (deck: string, page: number) => call<void>("show_page", { deck, page }),
  identify: (deck: string) => call<void>("identify", { deck }),
  listIcons: () => call<IconInfo[]>("list_icons"),
  importIcon: (path: string) => call<string>("import_icon", { path }),
  deleteIcon: (name: string) => call<void>("delete_icon", { name }),
  getLogs: () => call<LogLine[]>("get_logs"),
  openConfigDir: () => call<void>("open_config_dir"),
  openUrl: (url: string) => call<void>("open_url", { url }),
  discordResetAuth: () => call<void>("discord_reset_auth"),
  discordSetVolume: (userId: string, volume: number) => call<void>("discord_set_volume", { userId, volume }),
  discordToggleUserMute: (userId: string) => call<void>("discord_toggle_user_mute", { userId }),
  discordToggle: (what: "mute" | "deaf") => call<void>("discord_toggle", { what }),
};

export async function pickFile(filters: { name: string; extensions: string[] }[], save = false): Promise<string | null> {
  if (!isTauri) return null;
  const dialog = await import("@tauri-apps/plugin-dialog");
  if (save) return (await dialog.save({ filters, defaultPath: "flipdeck-config.json" })) ?? null;
  const r = await dialog.open({ multiple: false, filters });
  return typeof r === "string" ? r : null;
}
