// Mises à jour depuis les releases GitHub (plugin updater de Tauri).

import { isTauri } from "./api";
import type { Update } from "@tauri-apps/plugin-updater";

export type UpdateMode = "auto" | "ask" | "off";
type Phase = "idle" | "checking" | "uptodate" | "available" | "downloading" | "installing" | "error";

const RECHECK_MS = 6 * 60 * 60 * 1000; // l'appli vit dans la zone de notification : on revérifie toutes les 6 h

class Updates {
  phase = $state<Phase>("idle");
  version = $state<string | null>(null);
  notes = $state<string | null>(null);
  progress = $state(0); // 0..1
  error = $state<string | null>(null);
  lastCheck = $state<Date | null>(null);

  #update: Update | null = null;
  #timer: ReturnType<typeof setInterval> | undefined;
  #getMode: () => UpdateMode = () => "ask";

  /** Lance la vérification au démarrage puis périodiquement, selon le mode choisi. */
  start(getMode: () => UpdateMode) {
    this.#getMode = getMode;
    if (!isTauri) {
      // Aperçu web : ?mockupdate simule une mise à jour disponible.
      if (location.search.includes("mockupdate")) {
        this.version = "0.2.0";
        this.notes = "Flèches PAGE sans écran noir, page Discord plus réactive.";
        this.phase = "available";
      }
      return;
    }
    setTimeout(() => this.auto(), 4000);
    this.#timer = setInterval(() => this.auto(), RECHECK_MS);
  }

  stop() {
    clearInterval(this.#timer);
  }

  async auto() {
    const mode = this.#getMode();
    if (mode === "off" || this.phase === "downloading" || this.phase === "installing") return;
    await this.check(true);
    if (mode === "auto" && this.phase === "available") await this.install();
  }

  async check(silent = false) {
    if (!isTauri) return;
    this.phase = "checking";
    this.error = null;
    try {
      const { check } = await import("@tauri-apps/plugin-updater");
      const u = await check();
      this.lastCheck = new Date();
      if (u) {
        this.#update = u;
        this.version = u.version;
        this.notes = u.body ?? null;
        this.phase = "available";
      } else {
        this.phase = "uptodate";
      }
    } catch (e) {
      this.error = String(e);
      this.phase = silent ? "idle" : "error";
    }
  }

  async install() {
    if (!this.#update) return;
    this.phase = "downloading";
    this.progress = 0;
    let total = 0;
    let done = 0;
    try {
      await this.#update.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        else if (ev.event === "Progress") {
          done += ev.data.chunkLength;
          this.progress = total ? done / total : 0;
        } else if (ev.event === "Finished") this.phase = "installing";
      });
      // Sous Windows, l'installeur ferme l'appli et la relance lui-même ; ailleurs on relance.
      const { relaunch } = await import("@tauri-apps/plugin-process");
      await relaunch();
    } catch (e) {
      this.error = String(e);
      this.phase = "error";
    }
  }
}

export const updates = new Updates();
