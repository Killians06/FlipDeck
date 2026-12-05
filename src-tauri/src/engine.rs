//! Moteur : un thread qui possède l'état de chaque FIP branché.
//! Les callbacks du driver, Discord, le watcher de config et l'interface lui envoient des [`Msg`].

use crate::config::{Action, Deck, DeckConfig, PageKind, ROWS};
use crate::directoutput::{self as dout, Device};
use crate::audio::{AudioCmd, AudioLayout};
use crate::discord::DiscordLayout;
use crate::render::{Frame, Renderer};
use crate::Shared;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::Emitter;

// Pages DirectOutput.
// Mode « système » : une seule page (0) ; les flèches PAGE du FIP restent au driver
// (autres applis, écrans Saitek).
// Mode « pages » : un anneau de RING pages DirectOutput, la nôtre au centre. Les flèches
// déplacent le driver d'une page à sa voisine ; chaque page garde la dernière image qu'on y a
// dessinée (le driver n'accepte une image que sur la page affichée). Une fois visitées, les
// flèches passent donc d'une image prête à l'autre, sans écran noir.
// Quand on atteint le bord de l'anneau (ou qu'une autre page prend la main), on en construit
// un nouveau autour de la page courante, avec l'autre jeu de numéros, puis on retire l'ancien
// petit à petit.
const SYS_PAGE: u32 = 0;
const RING: u32 = 21;
const CENTER: u32 = RING / 2;
const BANKS: [u32; 2] = [100, 200];
const RECLAIM_DELAY: Duration = Duration::from_millis(80);

// Masques des « soft buttons » renvoyés par le driver
const RIGHT_CW: u32 = 0x002;
const RIGHT_CCW: u32 = 0x004;
const LEFT_CW: u32 = 0x008;
const LEFT_CCW: u32 = 0x010;
const S1: u32 = 0x020; // S1..S6 = 0x20 .. 0x400

pub enum Msg {
    DeviceAdded(Device),
    DeviceRemoved(Device),
    Buttons(Device, u32),
    PageActivated(Device, u32, bool),
    ConfigChanged,
    DiscordChanged,
    /// Nouvelles mesures système (une fois par seconde).
    MetricsChanged,
    /// Sorties audio, sortie par défaut ou volume modifiés.
    AudioChanged,
    /// Navigation. `deck` : id du deck visé, "all" pour tous, `None` = le FIP d'origine
    /// (ou tous si l'action vient de l'interface).
    GoToPage { origin: Option<Device>, deck: Option<String>, target: String },
    /// Affiche le nom du deck en grand sur son FIP, pour le repérer.
    Identify(String),
    ToggleSelectedUserMute(Option<Device>),
    Shutdown,
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    /// starting | ok | missing | error | unsupported
    pub driver: String,
    pub driver_message: Option<String>,
    pub panels: Vec<PanelInfo>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelInfo {
    pub id: String,
    pub serial: String,
    pub deck: String,
    pub page: usize,
}

struct Panel {
    prev_buttons: u32,
    page: usize,
    pressed: Option<usize>,
    active: bool,
    selected: Option<String>,
    /// Flèches capturées (mode « pages ») ou laissées au driver.
    capture: bool,
    /// Notre page a perdu la main au profit d'une page étrangère : on la reprend à cette échéance.
    reclaim_at: Option<Instant>,
    /// Reprises consécutives sans succès (évite de boucler si le driver résiste).
    reclaim_tries: u32,
    /// Premier numéro de l'anneau en service (BANKS).
    bank: u32,
    /// Position de la page affichée dans l'anneau (0..RING).
    cur: u32,
    /// Pages de l'ancien anneau à retirer (une par tick, RemovePage est lent).
    to_remove: Vec<u32>,
    /// Numéro de série du FIP et deck qui lui est associé.
    serial: String,
    deck: String,
    /// Écran d'identification affiché jusqu'à cette échéance.
    identify_until: Option<Instant>,
    /// Page Son : première sortie affichée (défilement à la molette gauche).
    audio_offset: usize,
}

impl Panel {
    fn display_page(&self) -> u32 {
        if self.capture { self.bank + self.cur } else { SYS_PAGE }
    }
}

struct Engine {
    shared: Arc<Shared>,
    panels: HashMap<Device, Panel>,
    renderer: Renderer,
    initialized: bool,
    /// Changements Discord en attente : regroupés pour un seul rafraîchissement.
    discord_dirty: bool,
    metrics_dirty: bool,
    audio_dirty: bool,
}

pub fn spawn(shared: Arc<Shared>, rx: Receiver<Msg>) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("flipdeck-engine".into())
        .spawn(move || {
            let renderer = Renderer::new(shared.paths.icons_dir.clone());
            let mut e = Engine { shared, panels: HashMap::new(), renderer, initialized: false, discord_dirty: false, metrics_dirty: false, audio_dirty: false };
            e.init_driver();
            'outer: loop {
                match rx.recv_timeout(Duration::from_millis(60)) {
                    Ok(Msg::Shutdown) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    Ok(m) => e.handle(m),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
                // On traite tout ce qui est en file avant de redessiner (rafales Discord).
                while let Ok(m) = rx.try_recv() {
                    if matches!(m, Msg::Shutdown) {
                        break 'outer;
                    }
                    e.handle(m);
                }
                e.flush_discord();
                e.flush_metrics();
                e.flush_audio();
                e.tick();
            }
            e.shutdown();
        })
        .expect("thread moteur")
}

/// Le deck d'un panneau (le premier si le sien n'existe plus).
fn deck_of<'a>(cfg: &'a DeckConfig, id: &str) -> &'a Deck {
    cfg.deck(id).unwrap_or(&cfg.decks[0])
}

impl Engine {
    fn cfg(&self) -> Arc<DeckConfig> {
        self.shared.config.read().clone()
    }

    fn set_driver(&self, state: &str, msg: Option<String>) {
        {
            let mut s = self.shared.status.write();
            s.driver = state.into();
            s.driver_message = msg;
        }
        self.publish_status();
    }

    fn publish_status(&self) {
        let st = {
            let mut s = self.shared.status.write();
            let mut panels: Vec<PanelInfo> = self
                .panels
                .iter()
                .map(|(d, p)| PanelInfo { id: format!("{d:X}"), serial: p.serial.clone(), deck: p.deck.clone(), page: p.page })
                .collect();
            panels.sort_by(|a, b| a.id.cmp(&b.id));
            s.panels = panels;
            s.clone()
        };
        let _ = self.shared.app.emit("status", st);
    }

    fn init_driver(&mut self) {
        self.set_driver("starting", Some("Chargement du driver…".into()));
        match dout::init(self.shared.tx.clone()) {
            Ok(devices) => {
                self.initialized = true;
                for d in devices {
                    self.add_device(d);
                }
                log::info!("{} Flight Instrument Panel(s) détecté(s)", self.panels.len());
                self.set_driver("ok", None);
            }
            Err(e) => {
                let msg = format!("{e:#}");
                log::error!("DirectOutput : {msg}");
                let state = if cfg!(windows) {
                    if msg.contains("introuvable") { "missing" } else { "error" }
                } else {
                    "unsupported"
                };
                self.set_driver(state, Some(msg));
            }
        }
    }

    /// Arrêt : DirectOutput_Deinitialize retire toutes nos pages d'un coup
    /// (les retirer une à une prendrait près d'une seconde).
    fn shutdown(&mut self) {
        self.panels.clear();
        if self.initialized {
            log::info!("DirectOutput : arrêt");
            dout::deinit();
        }
    }

    fn handle(&mut self, m: Msg) {
        match m {
            Msg::DeviceAdded(d) => {
                if self.initialized {
                    self.add_device(d);
                }
            }
            Msg::DeviceRemoved(d) => {
                if self.panels.remove(&d).is_some() {
                    log::info!("FIP retiré (0x{d:X})");
                    self.publish_status();
                }
            }
            Msg::Buttons(d, b) => self.on_buttons(d, b),
            Msg::PageActivated(d, page, on) => self.on_page(d, page, on),
            Msg::ConfigChanged => {
                self.renderer.clear_icons();
                // Associations FIP ↔ deck : modifiées dans l'interface, ou deck supprimé.
                let serials: Vec<(Device, String)> = self.panels.iter().map(|(d, p)| (*d, p.serial.clone())).collect();
                for (d, serial) in serials {
                    let id = crate::bind_deck(&self.shared, &serial);
                    if let Some(p) = self.panels.get_mut(&d) {
                        if p.deck != id {
                            log::info!("FIP {serial} : deck {id}");
                            p.deck = id;
                            p.page = 0;
                            p.selected = None;
                        }
                    }
                }
                let cfg = self.cfg();
                let capture = cfg.display.arrows_capture();
                for (d, p) in self.panels.iter_mut() {
                    let n = deck_of(&cfg, &p.deck).pages.len();
                    p.page = p.page.min(n.saturating_sub(1));
                    p.pressed = None;
                    if p.capture != capture {
                        log::info!("Flèches du FIP : mode {}", if capture { "pages FlipDeck" } else { "système" });
                        remove_pages(*d, p.capture, p.bank);
                        for pg in p.to_remove.drain(..) {
                            dout::remove_page(*d, pg);
                        }
                        p.capture = capture;
                        p.bank = BANKS[0];
                        p.cur = CENTER;
                        if let Err(e) = add_pages(*d, capture, p.bank) {
                            log::warn!("Changement de mode des flèches : {e:#}");
                        }
                        p.active = true;
                        p.reclaim_at = None;
                    }
                }
                self.refresh_all(true);
                self.publish_status();
            }
            Msg::DiscordChanged => self.discord_dirty = true,
            Msg::MetricsChanged => self.metrics_dirty = true,
            Msg::AudioChanged => self.audio_dirty = true,
            Msg::GoToPage { origin, deck, target } => {
                let ids: Vec<Device> = match (deck.as_deref(), origin) {
                    (Some("all"), _) | (None, None) => self.panels.keys().copied().collect(),
                    (Some(id), _) => self.panels.iter().filter(|(_, p)| p.deck == id).map(|(d, _)| *d).collect(),
                    (None, Some(d)) => vec![d],
                };
                for d in ids {
                    self.go_to(d, &target);
                }
            }
            Msg::Identify(deck_id) => {
                let cfg = self.cfg();
                let ids: Vec<Device> = self.panels.iter().filter(|(_, p)| p.deck == deck_id).map(|(d, _)| *d).collect();
                for d in ids {
                    let Some(p) = self.panels.get_mut(&d) else { continue };
                    let name = deck_of(&cfg, &p.deck).name.clone();
                    let sub = format!("N° de série {}", p.serial);
                    p.identify_until = Some(Instant::now() + Duration::from_millis(2500));
                    let target = p.display_page();
                    let pm = self.renderer.render_identify(&name, &sub, &cfg.display.accent);
                    dout::set_image(d, target, &crate::render::to_fip_bgr(&pm));
                }
            }
            Msg::ToggleSelectedUserMute(dev) => {
                let snap = self.shared.discord.snapshot();
                let sel = dev
                    .and_then(|d| self.panels.get(&d))
                    .and_then(|p| p.selected.clone())
                    .and_then(|id| snap.index_of(Some(&id)))
                    .or(if snap.members.is_empty() { None } else { Some(0) });
                if let Some(i) = sel {
                    self.shared.discord.toggle_user_mute(&snap.members[i].id);
                }
            }
            Msg::Shutdown => {}
        }
    }

    fn add_device(&mut self, d: Device) {
        if self.panels.contains_key(&d) || !dout::is_fip(d) {
            return;
        }
        let capture = self.cfg().display.arrows_capture();
        let serial = dout::serial(d);
        let deck = crate::bind_deck(&self.shared, &serial);
        if let Err(e) = dout::register(d).and_then(|_| add_pages(d, capture, BANKS[0])) {
            log::error!("Initialisation du FIP 0x{d:X} échouée : {e:#}");
            return;
        }
        self.panels.insert(
            d,
            Panel {
                prev_buttons: 0,
                page: 0,
                pressed: None,
                active: true,
                selected: None,
                capture,
                reclaim_at: None,
                reclaim_tries: 0,
                bank: BANKS[0],
                cur: CENTER,
                to_remove: vec![],
                serial: serial.clone(),
                deck: deck.clone(),
                identify_until: None,
                audio_offset: 0,
            },
        );
        let name = self.cfg().deck(&deck).map(|d| d.name.clone()).unwrap_or_default();
        log::info!("FIP ajouté (0x{d:X}, n° {serial}) : deck « {name} »");
        self.refresh(d, true);
        self.publish_status();
    }

    fn flush_discord(&mut self) {
        if !std::mem::take(&mut self.discord_dirty) {
            return;
        }
        let cfg = self.cfg();
        let ids: Vec<Device> = self
            .panels
            .iter()
            .filter(|(_, p)| deck_of(&cfg, &p.deck).pages.get(p.page).map_or(false, |pg| pg.kind == PageKind::Discord))
            .map(|(d, _)| *d)
            .collect();
        for d in ids {
            self.refresh(d, true);
        }
    }

    /// Redessine les FIP dont la page affichée contient des informations système.
    /// Redessine les FIP qui affichent une page Son ou un bouton Son (sortie en cours).
    fn flush_audio(&mut self) {
        if !std::mem::take(&mut self.audio_dirty) {
            return;
        }
        let cfg = self.cfg();
        let ids: Vec<Device> = self
            .panels
            .iter()
            .filter(|(_, p)| {
                deck_of(&cfg, &p.deck).pages.get(p.page).map_or(false, |pg| {
                    pg.kind == PageKind::Audio || pg.buttons.iter().any(|b| matches!(b.action, Some(Action::Audio { .. })))
                })
            })
            .map(|(d, _)| *d)
            .collect();
        for d in ids {
            self.refresh(d, true);
        }
    }

    fn flush_metrics(&mut self) {
        if !std::mem::take(&mut self.metrics_dirty) {
            return;
        }
        let cfg = self.cfg();
        let ids: Vec<Device> = self
            .panels
            .iter()
            .filter(|(_, p)| deck_of(&cfg, &p.deck).pages.get(p.page).map_or(false, |pg| pg.buttons.iter().any(|b| b.metric.is_some())))
            .map(|(d, _)| *d)
            .collect();
        for d in ids {
            self.refresh(d, false);
        }
    }

    fn on_page(&mut self, d: Device, page: u32, on: bool) {
        let cfg = self.cfg();
        let inverted = cfg.display.arrows == "pages-inverted";
        let Some(p) = self.panels.get_mut(&d) else { return };
        log::debug!("Page DirectOutput {page} {}", if on { "activée" } else { "désactivée" });

        if !p.capture {
            if page == SYS_PAGE {
                p.active = on;
                if on {
                    self.refresh(d, true);
                }
            }
            return;
        }

        // Pages d'un ancien anneau (en cours de retrait) : sans intérêt.
        if page < p.bank || page >= p.bank + RING {
            return;
        }
        let j = page - p.bank;

        if !on {
            if j == p.cur {
                // Si aucune de nos pages ne prend le relais, une page étrangère a pris la main.
                p.active = false;
                p.reclaim_at = Some(Instant::now() + RECLAIM_DELAY);
            }
            return;
        }

        let n = deck_of(&cfg, &p.deck).pages.len().max(1) as i64;
        if p.active || p.reclaim_at.is_some() {
            // Flèche : on se déplace d'autant de pages que dans l'anneau.
            let mut delta = j as i64 - p.cur as i64;
            if inverted {
                delta = -delta;
            }
            p.page = (p.page.min(n as usize - 1) as i64 + delta).rem_euclid(n) as usize;
            p.pressed = None;
            log::debug!("Flèche {} → page {}", if delta < 0 { "haut" } else { "bas" }, p.page + 1);
        }
        p.cur = j;
        p.active = true;
        p.reclaim_at = None;
        p.reclaim_tries = 0;
        // L'image en cache est sans doute déjà la bonne ; on la redessine dans tous les cas
        // (contenu modifié entre-temps, Discord…).
        self.refresh(d, true);
        self.publish_status();
    }

    /// Construit un nouvel anneau centré sur la page courante, puis programme le retrait de l'ancien.
    fn rebuild_ring(&mut self, d: Device) {
        let frame = self.frame(d);
        let Some(p) = self.panels.get_mut(&d) else { return };
        let old = p.bank;
        let new = if old == BANKS[0] { BANKS[1] } else { BANKS[0] };
        log::debug!("FIP 0x{d:X} : nouvel anneau de pages {new}..{}", new + RING - 1);
        // Des pages de ce jeu attendent encore d'être retirées (reconstructions rapprochées) :
        // on les retire maintenant pour pouvoir réutiliser leurs numéros.
        let (now_remove, later): (Vec<u32>, Vec<u32>) = p.to_remove.drain(..).partition(|pg| (new..new + RING).contains(pg));
        p.to_remove = later;
        for pg in now_remove {
            dout::remove_page(d, pg);
        }
        // Ordre d'ajout = ordre des numéros. Seule la page centrale est active ;
        // on y dessine dès qu'elle est ajoutée, avant d'ajouter la suite.
        for k in 0..RING {
            if let Err(e) = dout::add_page(d, new + k, k == CENTER) {
                log::warn!("Anneau du FIP 0x{d:X} : {e:#}");
            }
            if k == CENTER {
                if let Some((bgr, leds)) = &frame {
                    dout::set_image(d, new + k, bgr);
                    for (row, on) in leds.iter().enumerate() {
                        dout::set_led(d, new + k, row as u32 + 1, *on);
                    }
                }
            }
        }
        p.to_remove.extend((0..RING).map(|k| old + k));
        p.bank = new;
        p.cur = CENTER;
        p.active = true;
        p.reclaim_at = None;
    }

    /// Échéances : reprise de la main après une sortie vers une page étrangère,
    /// et retrait progressif des anciens anneaux.
    fn tick(&mut self) {
        let now = Instant::now();
        let cfg = self.cfg();
        let inverted = cfg.display.arrows == "pages-inverted";
        let mut due = vec![];
        let mut identified = vec![];
        for (d, p) in self.panels.iter_mut() {
            if let Some(pg) = p.to_remove.pop() {
                dout::remove_page(*d, pg);
            }
            if p.identify_until.map_or(false, |t| now >= t) {
                p.identify_until = None;
                identified.push(*d);
            }
            let n = deck_of(&cfg, &p.deck).pages.len().max(1);
            if !p.capture || p.active {
                continue;
            }
            if p.reclaim_at.map_or(false, |t| now >= t) {
                if p.reclaim_tries >= 3 {
                    log::warn!("FIP 0x{d:X} : le driver garde une autre page, FlipDeck abandonne la reprise");
                    p.reclaim_at = None;
                    continue;
                }
                p.reclaim_tries += 1;
                // Sortie par un bord de l'anneau : c'était une flèche, on avance quand même d'une page.
                let step: i64 = if p.cur == 0 { -1 } else if p.cur == RING - 1 { 1 } else { 0 };
                let step = if inverted { -step } else { step };
                p.page = (p.page.min(n - 1) as i64 + step).rem_euclid(n as i64) as usize;
                due.push(*d);
            }
        }
        for d in identified {
            self.refresh(d, true);
        }
        for d in due {
            log::debug!("FIP 0x{d:X} : page étrangère, FlipDeck reprend la main");
            self.rebuild_ring(d);
            self.publish_status();
        }
    }

    fn on_buttons(&mut self, d: Device, buttons: u32) {
        let cfg = self.cfg();
        let Some(p) = self.panels.get_mut(&d) else { return };
        let changed = buttons ^ p.prev_buttons;
        p.prev_buttons = buttons;
        log::debug!("Boutons brut=0x{buttons:04X} changé=0x{changed:04X}");
        if changed == 0 {
            return;
        }
        let pressed = changed & buttons;
        let released = changed & !buttons;
        let deck = deck_of(&cfg, &p.deck);
        let page_idx = p.page.min(deck.pages.len() - 1);
        let page = deck.pages[page_idx].clone();

        if page.kind == PageKind::Discord {
            let step = cfg.discord.volume_step.max(1);
            if pressed & LEFT_CW != 0 {
                self.move_selection(d, 1);
            }
            if pressed & LEFT_CCW != 0 {
                self.move_selection(d, -1);
            }
            if pressed & RIGHT_CW != 0 {
                self.adjust_volume(d, step);
            }
            if pressed & RIGHT_CCW != 0 {
                self.adjust_volume(d, -step);
            }
        } else {
            let k = &deck.knobs;
            // Page Son avec plus de sorties que de lignes libres : la molette gauche fait défiler la liste.
            let scroll = page.kind == PageKind::Audio && AudioLayout::max_offset(&page, &self.shared.audio.snapshot()) > 0;
            if scroll && pressed & (LEFT_CW | LEFT_CCW) != 0 {
                let max = AudioLayout::max_offset(&page, &self.shared.audio.snapshot());
                if let Some(p) = self.panels.get_mut(&d) {
                    let delta: i64 = if pressed & LEFT_CW != 0 { 1 } else { -1 };
                    p.audio_offset = (p.audio_offset.min(max) as i64 + delta).clamp(0, max as i64) as usize;
                }
                self.refresh(d, true);
            }
            for (mask, act) in [(RIGHT_CW, &k.right.clockwise), (RIGHT_CCW, &k.right.counter_clockwise), (LEFT_CW, &k.left.clockwise), (LEFT_CCW, &k.left.counter_clockwise)] {
                if scroll && mask & (LEFT_CW | LEFT_CCW) != 0 {
                    continue;
                }
                if pressed & mask != 0 {
                    if let Some(a) = act {
                        run_action(&self.shared, a, Some(d));
                    }
                }
            }
        }

        for row in 0..ROWS {
            let mask = S1 << row;
            if pressed & mask != 0 {
                let btn = &page.buttons[row];
                if btn.is_empty() {
                    // Page Discord : le bouton en face d'un membre le sélectionne
                    if page.kind == PageKind::Discord {
                        let snap = self.shared.discord.snapshot();
                        let sel = self.panels.get(&d).and_then(|p| p.selected.clone());
                        let l = DiscordLayout::compute(&page, &snap, sel.as_deref());
                        if let Some(m) = &l.row_member[row] {
                            if let Some(p) = self.panels.get_mut(&d) {
                                p.selected = Some(m.id.clone());
                            }
                            self.refresh(d, true);
                        }
                    }
                    // Page Son : le bouton en face d'une sortie la choisit
                    if page.kind == PageKind::Audio {
                        let snap = self.shared.audio.snapshot();
                        let offset = self.panels.get(&d).map_or(0, |p| p.audio_offset);
                        if let Some(dev) = &AudioLayout::compute(&page, &snap, offset).row_device[row] {
                            self.shared.audio.send(AudioCmd::Set(dev.id.clone()));
                            if let Some(p) = self.panels.get_mut(&d) {
                                p.pressed = Some(row);
                            }
                            self.refresh(d, false);
                        }
                    }
                    continue;
                }
                if let Some(p) = self.panels.get_mut(&d) {
                    p.pressed = Some(row);
                }
                self.refresh(d, false);
                if let Some(a) = &btn.action {
                    run_action(&self.shared, a, Some(d));
                }
            } else if released & mask != 0 {
                let was = self.panels.get(&d).map_or(false, |p| p.pressed == Some(row));
                if was {
                    if let Some(p) = self.panels.get_mut(&d) {
                        p.pressed = None;
                    }
                    self.refresh(d, false);
                }
            }
        }
    }

    fn go_to(&mut self, d: Device, target: &str) {
        let cfg = self.cfg();
        let Some(p) = self.panels.get_mut(&d) else { return };
        let idx = deck_of(&cfg, &p.deck).resolve_page(p.page, target);
        if idx == p.page {
            return;
        }
        p.page = idx;
        p.pressed = None;
        self.refresh(d, true);
        self.publish_status();
    }

    fn move_selection(&mut self, d: Device, delta: i32) {
        let snap = self.shared.discord.snapshot();
        if snap.members.is_empty() {
            return;
        }
        let Some(p) = self.panels.get_mut(&d) else { return };
        let i = match snap.index_of(p.selected.as_deref()) {
            None => 0,
            Some(i) => (i as i32 + delta).clamp(0, snap.members.len() as i32 - 1) as usize,
        };
        p.selected = Some(snap.members[i].id.clone());
        self.refresh(d, true);
    }

    fn adjust_volume(&mut self, d: Device, delta: i32) {
        let snap = self.shared.discord.snapshot();
        let Some(p) = self.panels.get_mut(&d) else { return };
        let i = snap.index_of(p.selected.as_deref()).unwrap_or(0);
        let Some(m) = snap.members.get(i) else { return };
        p.selected = Some(m.id.clone());
        // Arrondi au pas pour retomber pile sur 100 %
        let step = delta.abs().max(1) as f32;
        let target = (((m.volume + delta) as f32) / step).round() as i32 * step as i32;
        self.shared.discord.set_volume(&m.id, target);
    }

    fn refresh_all(&mut self, leds: bool) {
        for d in self.panels.keys().copied().collect::<Vec<_>>() {
            self.refresh(d, leds);
        }
    }

    /// Image BGR prête pour le FIP et état des LED, pour la page courante du panneau.
    fn frame(&mut self, d: Device) -> Option<(Vec<u8>, [bool; ROWS])> {
        let cfg = self.cfg();
        let snap = self.shared.discord.snapshot();
        let metrics = self.shared.metrics.read().clone();
        let audio = self.shared.audio.snapshot();
        let p = self.panels.get_mut(&d)?;
        let deck = deck_of(&cfg, &p.deck);
        let page_idx = p.page.min(deck.pages.len() - 1);
        let page = &deck.pages[page_idx];
        if page.kind == PageKind::Discord && snap.index_of(p.selected.as_deref()).is_none() {
            p.selected = snap.members.first().map(|m| m.id.clone());
        }
        let selected = p.selected.clone();
        let pressed = p.pressed;
        let audio_offset = p.audio_offset;
        let (pm, dynamic) = self.renderer.render(&Frame {
            cfg: &cfg,
            deck,
            page_index: page_idx,
            pressed_row: pressed,
            discord: &snap,
            selected_member: selected.as_deref(),
            highlight_row: None,
            metrics: &metrics,
            audio: &audio,
            audio_offset,
        });
        let mut leds = [false; ROWS];
        for (row, led) in leds.iter_mut().enumerate() {
            *led = !page.buttons[row].is_empty() || dynamic[row];
        }
        Some((crate::render::to_fip_bgr(&pm), leds))
    }

    fn refresh(&mut self, d: Device, leds: bool) {
        let Some(p) = self.panels.get(&d) else { return };
        // Pendant l'écran d'identification, on ne redessine pas par-dessus.
        if !p.active || p.identify_until.is_some() {
            return;
        }
        let target = p.display_page();
        let Some((bgr, led_state)) = self.frame(d) else { return };
        dout::set_image(d, target, &bgr);
        if leds {
            for (row, on) in led_state.iter().enumerate() {
                dout::set_led(d, target, row as u32 + 1, *on);
            }
        }
    }
}

fn add_pages(d: Device, capture: bool, bank: u32) -> anyhow::Result<()> {
    if capture {
        // Ordre d'ajout = ordre des numéros, seule la page centrale est active.
        for k in 0..RING {
            dout::add_page(d, bank + k, k == CENTER)?;
        }
    } else {
        dout::add_page(d, SYS_PAGE, true)?;
    }
    Ok(())
}

fn remove_pages(d: Device, capture: bool, bank: u32) {
    if capture {
        for k in 0..RING {
            dout::remove_page(d, bank + k);
        }
    } else {
        dout::remove_page(d, SYS_PAGE);
    }
}

// ───────────────────────── Actions ─────────────────────────

/// Exécute une action. `panel` = FIP à l'origine (None : depuis l'interface).
pub fn run_action(shared: &Arc<Shared>, action: &Action, panel: Option<Device>) {
    match action {
        Action::Page { target, deck } => {
            let _ = shared.tx.send(Msg::GoToPage { origin: panel, deck: deck.clone(), target: target.clone() });
        }
        Action::Audio { command, devices } => shared.audio.send(match command.as_str() {
            "set" => match devices.first() {
                Some(id) => AudioCmd::Set(id.clone()),
                None => return,
            },
            "next" => AudioCmd::Next,
            _ => AudioCmd::Toggle(devices.clone()),
        }),
        Action::Discord { command } => match command.to_lowercase().as_str() {
            "mute" => shared.discord.toggle_self_mute(),
            "deaf" => shared.discord.toggle_self_deaf(),
            "muteuser" => {
                let _ = shared.tx.send(Msg::ToggleSelectedUserMute(panel));
            }
            other => log::warn!("Commande Discord inconnue : '{other}'"),
        },
        Action::Multi { delay_ms, steps } => {
            let (shared, steps, delay) = (shared.clone(), steps.clone(), *delay_ms);
            std::thread::spawn(move || {
                for s in &steps {
                    run_action(&shared, s, panel);
                    if delay > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(delay));
                    }
                }
            });
        }
        other => {
            // Clavier et lancement : hors du thread moteur pour ne jamais le bloquer.
            let a = other.clone();
            std::thread::spawn(move || {
                if let Err(e) = run_system_action(&a) {
                    log::error!("Action échouée : {e:#}");
                }
            });
        }
    }
}

pub fn run_system_action(a: &Action) -> anyhow::Result<()> {
    use crate::input;
    match a {
        Action::Keys { keys } => input::send_combo(&input::parse_combo(keys)?),
        Action::Media { media } => input::send_combo(&[input::parse_key(media)?]),
        Action::Text { text } => input::send_text(text),
        Action::Run { path, args } => input::shell_open(&input::expand_env(path), &input::expand_env(args))?,
        Action::Url { url } => input::shell_open(url, "")?,
        _ => {}
    }
    Ok(())
}
