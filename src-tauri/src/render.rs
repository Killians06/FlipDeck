//! Dessin de l'écran du FIP (320×240) : une ligne de 40 px par bouton S1..S6,
//! et une bande à droite avec le nom de la page et la pagination.

use crate::config::{Action, Button, Deck, DeckConfig, PageKind, ROWS};
use crate::discord::{DiscordLayout, DiscordSnapshot, DiscordStatus, VoiceMember};
use crate::audio::{AudioDevice, AudioLayout, AudioSnapshot};
use crate::metrics::Metrics;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use std::collections::HashMap;
use std::path::PathBuf;
use tiny_skia::*;

pub const W: u32 = 320;
pub const H: u32 = 240;
const ROW_H: f32 = 40.0;
const STRIP_W: f32 = 46.0;

#[derive(Clone, Copy)]
struct Rgb(u8, u8, u8);

impl Rgb {
    fn color(self, a: u8) -> Color {
        Color::from_rgba8(self.0, self.1, self.2, a)
    }
    fn mix(self, o: Rgb, t: f32) -> Rgb {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgb(m(self.0, o.0), m(self.1, o.1), m(self.2, o.2))
    }
    fn luma(self) -> f32 {
        0.2126 * self.0 as f32 + 0.7152 * self.1 as f32 + 0.0722 * self.2 as f32
    }
}

const BG_TOP: Rgb = Rgb(13, 14, 19);
const BG_BOTTOM: Rgb = Rgb(8, 9, 12);
const TILE: Rgb = Rgb(27, 30, 39);
const TILE_EDGE: Rgb = Rgb(40, 44, 56);
const TEXT: Rgb = Rgb(236, 238, 243);
const MUTED: Rgb = Rgb(120, 126, 142);
const WHITE: Rgb = Rgb(255, 255, 255);
const BLURPLE: Rgb = Rgb(88, 101, 242);
const SPEAK: Rgb = Rgb(35, 165, 90);
const RED: Rgb = Rgb(242, 63, 67);

pub fn parse_hex(s: Option<&str>) -> Option<(u8, u8, u8)> {
    let s = s?.trim().trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        6 => Some(((v >> 16) as u8, (v >> 8) as u8, v as u8)),
        3 => {
            let (r, g, b) = ((v >> 8) & 0xF, (v >> 4) & 0xF, v & 0xF);
            Some(((r * 17) as u8, (g * 17) as u8, (b * 17) as u8))
        }
        _ => None,
    }
}

fn hex(s: Option<&str>) -> Option<Rgb> {
    parse_hex(s).map(|(r, g, b)| Rgb(r, g, b))
}

struct Fonts {
    medium: FontRef<'static>,
    semibold: FontRef<'static>,
    bold: FontRef<'static>,
}

pub struct Frame<'a> {
    pub cfg: &'a DeckConfig,
    /// Le deck (FIP) dont on dessine une page.
    pub deck: &'a Deck,
    pub page_index: usize,
    pub pressed_row: Option<usize>,
    pub discord: &'a DiscordSnapshot,
    pub selected_member: Option<&'a str>,
    /// Ligne mise en évidence dans l'éditeur (contour), jamais envoyée au FIP.
    pub highlight_row: Option<usize>,
    /// Informations système (lignes qui affichent CPU, RAM…).
    pub metrics: &'a Metrics,
    /// Sorties audio, et premier élément affiché de la liste (défilement à la molette).
    pub audio: &'a AudioSnapshot,
    pub audio_offset: usize,
}

pub struct Renderer {
    fonts: Fonts,
    icons: HashMap<String, Option<Pixmap>>,
    icons_dir: PathBuf,
}

impl Renderer {
    pub fn new(icons_dir: PathBuf) -> Self {
        let f = |b: &'static [u8]| FontRef::try_from_slice(b).expect("police intégrée invalide");
        Self {
            fonts: Fonts {
                medium: f(include_bytes!("../assets/fonts/Inter-Medium.otf")),
                semibold: f(include_bytes!("../assets/fonts/Inter-SemiBold.otf")),
                bold: f(include_bytes!("../assets/fonts/Inter-Bold.otf")),
            },
            icons: HashMap::new(),
            icons_dir,
        }
    }

    pub fn clear_icons(&mut self) {
        self.icons.clear();
    }

    /// Renvoie l'image et, pour chaque ligne, si elle affiche un élément dynamique (pour les LED).
    pub fn render(&mut self, f: &Frame) -> (Pixmap, [bool; ROWS]) {
        let mut pm = Pixmap::new(W, H).unwrap();
        // Fond : léger dégradé vertical
        if let Some(sh) = LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(0.0, H as f32),
            vec![GradientStop::new(0.0, BG_TOP.color(255)), GradientStop::new(1.0, BG_BOTTOM.color(255))],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let paint = Paint { shader: sh, ..Default::default() };
            pm.fill_rect(Rect::from_xywh(0.0, 0.0, W as f32, H as f32).unwrap(), &paint, Transform::identity(), None);
        }

        let cfg = f.cfg;
        let pages = &f.deck.pages;
        let pi = f.page_index.min(pages.len().saturating_sub(1));
        let page = &pages[pi];
        let accent = hex(Some(&cfg.display.accent)).unwrap_or(Rgb(124, 92, 255));
        let strip = cfg.display.show_strip;
        let tile_right = if strip { W as f32 - STRIP_W - 6.0 } else { W as f32 - 4.0 };

        // Lignes occupées par un élément dynamique (membre Discord, sortie audio) : LED allumée.
        let mut dynamic = [false; ROWS];
        let pressed = |row: usize| f.pressed_row == Some(row);
        if page.kind == PageKind::Discord {
            let l = DiscordLayout::compute(page, f.discord, f.selected_member);
            for row in 0..ROWS {
                let b = &page.buttons[row];
                if !b.is_empty() {
                    self.draw_any(&mut pm, f, b, row, pressed(row), accent, tile_right);
                } else if let Some(m) = &l.row_member[row] {
                    dynamic[row] = true;
                    let sel = Some(m.id.as_str()) == f.selected_member;
                    let above = Some(row) == l.first_free && l.more_above;
                    let below = Some(row) == l.last_free && l.more_below;
                    self.draw_member(&mut pm, m, row, sel, above, below, tile_right);
                }
            }
            if !f.discord.in_channel() || f.discord.members.is_empty() {
                if let (Some(a), Some(b)) = (l.first_free, l.last_free) {
                    let msg = if !f.discord.in_channel() {
                        match f.discord.status {
                            DiscordStatus::Ready => "Pas dans un salon vocal".to_string(),
                            _ => f.discord.message.clone().unwrap_or_else(|| "Discord…".into()),
                        }
                    } else {
                        "Personne d'autre dans le salon".into()
                    };
                    let y0 = a as f32 * ROW_H;
                    let y1 = (b + 1) as f32 * ROW_H;
                    self.draw_discord_placeholder(&mut pm, &msg, 4.0, y0, tile_right, y1);
                }
            }
        } else if page.kind == PageKind::Audio {
            let l = AudioLayout::compute(page, f.audio, f.audio_offset);
            for row in 0..ROWS {
                let b = &page.buttons[row];
                if !b.is_empty() {
                    self.draw_any(&mut pm, f, b, row, pressed(row), accent, tile_right);
                } else if let Some(d) = &l.row_device[row] {
                    dynamic[row] = true;
                    let above = Some(row) == l.first_free && l.more_above;
                    let below = Some(row) == l.last_free && l.more_below;
                    self.draw_audio_device(&mut pm, d, f.audio, row, pressed(row), above, below, accent, tile_right);
                }
            }
            if f.audio.devices.is_empty() {
                if let (Some(a), Some(b)) = (l.first_free, l.last_free) {
                    let msg = if f.audio.available { "Aucune sortie audio active" } else { "Sorties audio indisponibles" };
                    self.draw_discord_placeholder(&mut pm, msg, 4.0, a as f32 * ROW_H, tile_right, (b + 1) as f32 * ROW_H);
                }
            }
        } else {
            for row in 0..ROWS {
                self.draw_any(&mut pm, f, &page.buttons[row], row, pressed(row), accent, tile_right);
            }
        }

        if let Some(r) = f.highlight_row {
            let rect = tile_rect(r, tile_right);
            if let Some(p) = rounded(rect.0 - 1.5, rect.1 - 1.5, rect.2 + 3.0, rect.3 + 3.0, 9.5) {
                stroke(&mut pm, &p, WHITE.color(230), 1.5);
            }
        }

        if strip {
            let title = if page.kind == PageKind::Discord && f.discord.in_channel() {
                f.discord.channel_name.clone().unwrap_or_default()
            } else {
                page.name.clone()
            };
            self.draw_strip(&mut pm, &title, pi, pages.len(), accent);
        }
        (pm, dynamic)
    }

    /// Un bouton configuré : info système, ou bouton classique (avec l'état Discord / Son).
    #[allow(clippy::too_many_arguments)]
    fn draw_any(&mut self, pm: &mut Pixmap, f: &Frame, b: &Button, row: usize, pressed: bool, accent: Rgb, right: f32) {
        if b.metric.is_some() {
            self.draw_metric(pm, b, row, pressed, accent, right, f.metrics);
            return;
        }
        let mut active = false;
        let mut shown = None;
        match &b.action {
            Some(Action::Discord { command }) => {
                active = match command.to_lowercase().as_str() {
                    "mute" => f.discord.self_mute,
                    "deaf" => f.discord.self_deaf,
                    _ => false,
                };
            }
            Some(Action::Audio { command, devices }) => {
                let current = f.audio.default_device();
                if command == "set" {
                    // Allumé quand cette sortie est celle en cours.
                    active = devices.first().is_some_and(|id| current.is_some_and(|c| &c.id == id));
                }
                // Sans libellé : on affiche la sortie visée ou celle en cours.
                if b.label.as_deref().map_or(true, |l| l.trim().is_empty()) {
                    let name = if command == "set" { devices.first().and_then(|id| f.audio.name_of(id)) } else { current.map(|c| c.name.as_str()) };
                    shown = Some(Button { label: Some(name.unwrap_or("Sortie audio").to_string()), ..b.clone() });
                }
            }
            _ => {}
        }
        self.draw_button(pm, shown.as_ref().unwrap_or(b), row, pressed || active, accent, right);
    }

    /// Une sortie audio de la page Son. La sortie en cours est en surbrillance, avec son volume.
    #[allow(clippy::too_many_arguments)]
    fn draw_audio_device(&mut self, pm: &mut Pixmap, d: &AudioDevice, snap: &AudioSnapshot, row: usize, pressed: bool, above: bool, below: bool, accent: Rgb, right: f32) {
        let (x, y, w, h) = tile_rect(row, right);
        let path = rounded(x, y, w, h, 8.0).unwrap();
        let on = d.is_default;
        if on {
            fill_gradient(pm, &path, y, y + h, accent.mix(WHITE, 0.08), accent.mix(Rgb(0, 0, 0), 0.15));
        } else if pressed {
            fill_gradient(pm, &path, y, y + h, accent.mix(TILE, 0.55), accent.mix(TILE, 0.75));
        } else {
            fill_gradient(pm, &path, y, y + h, TILE.mix(WHITE, 0.035), TILE);
            stroke(pm, &path, TILE_EDGE.color(255), 1.0);
        }
        let text_on = if accent.luma() > 170.0 { Rgb(18, 18, 22) } else { WHITE };

        // Icône du type de sortie
        let (ix, iy, is) = (x + 10.0, y + (h - 26.0) / 2.0, 26.0);
        if let Some(chip) = rounded(ix, iy, is, is, 7.0) {
            fill(pm, &chip, if on { Rgb(0, 0, 0).color(45) } else { accent.color(40) });
        }
        let glyph = if on { text_on } else { accent.mix(WHITE, 0.3) };
        draw_device_glyph(pm, &d.kind, ix + is / 2.0, iy + is / 2.0, glyph.color(255));

        let tx = ix + is + 9.0;
        let rx = x + w - 12.0;
        let semi = self.fonts.semibold.clone();
        let medium = self.fonts.medium.clone();
        if on {
            let vol = if snap.muted { "MUET".to_string() } else { snap.volume.map(|v| format!("{} %", (v * 100.0).round())).unwrap_or_default() };
            let vw = text_width(&medium, 11.0, &vol);
            draw_text(pm, &medium, 11.0, rx - vw, y + 16.0, text_on.color(220), &vol);
            let name = ellipsize(&semi, 13.5, &d.name, rx - vw - tx - 8.0);
            draw_text(pm, &semi, 13.5, tx, y + 16.0, text_on.color(255), &name);
            // Volume de la sortie en cours
            let (bx, bw, by) = (tx, rx - tx, y + h - 9.0);
            if let Some(track) = rounded(bx, by, bw, 3.0, 1.5) {
                fill(pm, &track, Rgb(0, 0, 0).color(70));
            }
            let level = if snap.muted { 0.0 } else { snap.volume.unwrap_or(0.0).clamp(0.0, 1.0) };
            if level > 0.0 {
                if let Some(bar) = rounded(bx, by, (bw * level).max(3.0), 3.0, 1.5) {
                    fill(pm, &bar, text_on.color(235));
                }
            }
        } else {
            let name = ellipsize(&semi, 13.5, &d.name, rx - tx);
            draw_text(pm, &semi, 13.5, tx, y + 16.0, TEXT.color(255), &name);
            if !d.detail.is_empty() {
                let detail = ellipsize(&medium, 10.0, &d.detail, rx - tx);
                draw_text(pm, &medium, 10.0, tx, y + 28.0, MUTED.color(255), &detail);
            }
        }

        let ac = if on { text_on.color(255) } else { MUTED.color(255) };
        if above {
            tri(pm, x + w - 6.0, y + 3.0, x + w - 10.0, y + 8.0, x + w - 2.0, y + 8.0, ac);
        }
        if below {
            tri(pm, x + w - 6.0, y + h - 3.0, x + w - 10.0, y + h - 8.0, x + w - 2.0, y + h - 8.0, ac);
        }
    }

    /// Écran d'identification : le nom du deck en grand, pour savoir quel FIP est lequel.
    pub fn render_identify(&mut self, name: &str, subtitle: &str, accent: &str) -> Pixmap {
        let mut pm = Pixmap::new(W, H).unwrap();
        let accent = hex(Some(accent)).unwrap_or(Rgb(124, 92, 255));
        pm.fill(BG_BOTTOM.color(255));
        if let Some(p) = rounded(10.0, 10.0, W as f32 - 20.0, H as f32 - 20.0, 18.0) {
            fill_gradient(&mut pm, &p, 10.0, H as f32 - 10.0, accent.mix(Rgb(0, 0, 0), 0.25), accent.mix(Rgb(0, 0, 0), 0.6));
            stroke(&mut pm, &p, accent.mix(WHITE, 0.3).color(255), 2.0);
        }
        let bold = self.fonts.bold.clone();
        let mut size = 34.0;
        while size > 14.0 && text_width(&bold, size, name) > W as f32 - 50.0 {
            size -= 1.0;
        }
        let name = ellipsize(&bold, size, name, W as f32 - 50.0);
        text_centered(&mut pm, &bold, size, W as f32 / 2.0, H as f32 / 2.0 - 10.0, WHITE, &name);
        let medium = self.fonts.medium.clone();
        let sub = ellipsize(&medium, 13.0, subtitle, W as f32 - 50.0);
        text_centered(&mut pm, &medium, 13.0, W as f32 / 2.0, H as f32 / 2.0 + 26.0, WHITE.mix(accent, 0.25), &sub);
        pm
    }

    /// Ligne d'information système : libellé, valeur, petite courbe et jauge.
    #[allow(clippy::too_many_arguments)]
    fn draw_metric(&mut self, pm: &mut Pixmap, b: &Button, row: usize, pressed: bool, default_accent: Rgb, right: f32, m: &Metrics) {
        let id = b.metric.as_deref().unwrap_or("");
        let r = m.reading(id);
        let accent = hex(b.color.as_deref()).unwrap_or(default_accent);
        let (x, y, w, h) = tile_rect(row, right);
        let path = rounded(x, y, w, h, 8.0).unwrap();
        if pressed {
            fill_gradient(pm, &path, y, y + h, accent.mix(TILE, 0.55), accent.mix(TILE, 0.75));
        } else {
            fill_gradient(pm, &path, y, y + h, TILE.mix(WHITE, 0.035), TILE);
        }
        stroke(pm, &path, TILE_EDGE.color(255), 1.0);
        if let Some(bar) = rounded(x + 3.0, y + 8.0, 3.0, h - 16.0, 1.5) {
            fill(pm, &bar, accent.color(255));
        }

        let label = b.label.as_deref().filter(|l| !l.trim().is_empty()).map(str::to_string).unwrap_or(r.label.clone());
        let bold = self.fonts.bold.clone();
        let semi = self.fonts.semibold.clone();
        let medium = self.fonts.medium.clone();
        let lx = x + 13.0;

        if id == "clock" {
            text_vcenter(pm, &bold, 19.0, lx, y + h / 2.0, TEXT.color(255), &r.value);
            if let Some(d) = &r.detail {
                let dw = text_width(&medium, 12.0, d);
                text_vcenter(pm, &medium, 12.0, x + w - 12.0 - dw, y + h / 2.0, MUTED.mix(WHITE, 0.25).color(255), d);
            }
            return;
        }

        // Partie gauche : libellé (+ détail) puis valeur.
        let split = x + w * 0.56;
        let max_left = split - lx - 6.0;
        let up = label.to_uppercase();
        let lw = text_width_spaced(&bold, 10.0, &up, 0.8);
        draw_text_spaced(pm, &bold, 10.0, lx, y + 13.0, accent.mix(WHITE, 0.35).color(255), &up, 0.8);
        if let Some(d) = &r.detail {
            let room = max_left - lw - 6.0;
            if room > 20.0 {
                let d = ellipsize(&medium, 10.0, d, room);
                draw_text(pm, &medium, 10.0, lx + lw + 6.0, y + 13.0, MUTED.color(255), &d);
            }
        }
        let value = ellipsize(&semi, 14.5, &r.value, max_left + 4.0);
        draw_text(pm, &semi, 14.5, lx, y + 28.5, TEXT.color(255), &value);

        // Partie droite : courbe des 60 dernières secondes et jauge.
        let (rx0, rx1) = (split + 2.0, x + w - 11.0);
        let level = r.fraction.unwrap_or(0.0).clamp(0.0, 1.0);
        let gauge = if r.alert && level >= 0.9 {
            RED
        } else if r.alert && level >= 0.75 {
            Rgb(245, 165, 36)
        } else {
            accent
        };
        if let Some(hist) = m.history.get(id).filter(|h| h.len() >= 2) {
            let peak = if id == "net" { hist.iter().cloned().fold(0.0f32, f32::max).max(1.0) } else { 1.0 };
            let (top, bottom) = (y + 6.0, y + 21.0);
            let n = hist.len();
            let step = (rx1 - rx0) / (crate::metrics::HISTORY - 1) as f32;
            let start = rx1 - step * (n - 1) as f32;
            let mut pb = PathBuilder::new();
            pb.move_to(start, bottom);
            for (i, v) in hist.iter().enumerate() {
                let fy = bottom - (v / peak).clamp(0.0, 1.0) * (bottom - top);
                pb.line_to(start + step * i as f32, fy);
            }
            pb.line_to(rx1, bottom);
            pb.close();
            if let Some(area) = pb.finish() {
                fill(pm, &area, gauge.color(55));
            }
            let mut pl = PathBuilder::new();
            for (i, v) in hist.iter().enumerate() {
                let fy = bottom - (v / peak).clamp(0.0, 1.0) * (bottom - top);
                if i == 0 {
                    pl.move_to(start, fy);
                } else {
                    pl.line_to(start + step * i as f32, fy);
                }
            }
            if let Some(line) = pl.finish() {
                stroke(pm, &line, gauge.mix(WHITE, 0.15).color(220), 1.2);
            }
        }
        if r.fraction.is_some() {
            if let Some(track) = rounded(rx0, y + 24.5, rx1 - rx0, 4.0, 2.0) {
                fill(pm, &track, Rgb(44, 48, 60).color(255));
            }
            if level > 0.0 {
                if let Some(bar) = rounded(rx0, y + 24.5, ((rx1 - rx0) * level).max(4.0), 4.0, 2.0) {
                    fill(pm, &bar, gauge.color(255));
                }
            }
        }
    }

    fn draw_button(&mut self, pm: &mut Pixmap, b: &Button, row: usize, pressed: bool, default_accent: Rgb, right: f32) {
        if b.is_empty() {
            return;
        }
        let accent = hex(b.color.as_deref()).unwrap_or(default_accent);
        let (x, y, w, h) = tile_rect(row, right);
        let path = rounded(x, y, w, h, 8.0).unwrap();

        if pressed {
            let top = accent.mix(WHITE, 0.08);
            let bottom = accent.mix(Rgb(0, 0, 0), 0.18);
            fill_gradient(pm, &path, y, y + h, top, bottom);
        } else {
            fill_gradient(pm, &path, y, y + h, TILE.mix(WHITE, 0.035), TILE);
            stroke(pm, &path, TILE_EDGE.color(255), 1.0);
            // Liseré d'accent
            if let Some(bar) = rounded(x + 3.0, y + 8.0, 3.0, h - 16.0, 1.5) {
                fill(pm, &bar, accent.color(255));
            }
        }

        // Icône ou pastille avec l'initiale
        let (ix, iy, is) = (x + 12.0, y + (h - 26.0) / 2.0, 26.0);
        let on_accent_text = if accent.luma() > 170.0 { Rgb(18, 18, 22) } else { WHITE };
        if let Some(icon) = self.icon(b.icon.as_deref()) {
            let chip = rounded(ix - 1.0, iy - 1.0, is + 2.0, is + 2.0, 7.0).unwrap();
            fill(pm, &chip, if pressed { Rgb(0, 0, 0).color(45) } else { accent.color(38) });
            let s = (is - 4.0) / icon.width().max(icon.height()) as f32;
            let dx = ix + 2.0 + ((is - 4.0) - icon.width() as f32 * s) / 2.0;
            let dy = iy + 2.0 + ((is - 4.0) - icon.height() as f32 * s) / 2.0;
            let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
            pm.draw_pixmap(0, 0, icon.as_ref(), &paint, Transform::from_row(s, 0.0, 0.0, s, dx, dy), None);
        } else {
            let chip = rounded(ix, iy, is, is, 7.0).unwrap();
            fill(pm, &chip, if pressed { Rgb(0, 0, 0).color(45) } else { accent.color(40) });
            let initial: String = b.label.as_deref().unwrap_or("•").trim().chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "•".into());
            let col = if pressed { on_accent_text } else { accent.mix(WHITE, 0.25) };
            let font = self.fonts.bold.clone();
            text_centered(pm, &font, 14.0, ix + is / 2.0, iy + is / 2.0, col, &initial);
        }

        // Libellé
        let label = b.label.as_deref().unwrap_or("");
        let tx = ix + is + 10.0;
        let mut max_w = x + w - tx - 10.0;
        let hint = action_hint(b.action.as_ref());
        if let Some(kind) = hint {
            max_w -= 14.0;
            let col = if pressed { on_accent_text.color(200) } else { MUTED.color(255) };
            draw_glyph_hint(pm, kind, x + w - 16.0, y + h / 2.0, col);
        }
        let font = self.fonts.semibold.clone();
        let txt = ellipsize(&font, 14.0, label, max_w);
        let col = if pressed { on_accent_text } else { TEXT };
        text_vcenter(pm, &font, 14.0, tx, y + h / 2.0, col.color(255), &txt);
    }

    fn draw_member(&mut self, pm: &mut Pixmap, m: &VoiceMember, row: usize, selected: bool, above: bool, below: bool, right: f32) {
        let (x, y, w, h) = tile_rect(row, right);
        let path = rounded(x, y, w, h, 8.0).unwrap();
        if selected {
            fill_gradient(pm, &path, y, y + h, BLURPLE.mix(WHITE, 0.08), BLURPLE.mix(Rgb(0, 0, 0), 0.12));
        } else {
            fill_gradient(pm, &path, y, y + h, TILE.mix(WHITE, 0.035), TILE);
            stroke(pm, &path, TILE_EDGE.color(255), 1.0);
        }

        // Avatar
        let (cx, cy, r) = (x + 22.0, y + 15.0, 11.0);
        let circle = PathBuilder::from_circle(cx, cy, r).unwrap();
        fill(pm, &circle, if selected { WHITE.color(60) } else { BLURPLE.color(70) });
        let init: String = m.name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        let font = self.fonts.bold.clone();
        text_centered(pm, &font, 12.0, cx, cy, if selected { WHITE } else { Rgb(186, 192, 255) }, &init);
        if m.speaking {
            let ring = PathBuilder::from_circle(cx, cy, r + 2.0).unwrap();
            stroke(pm, &ring, SPEAK.color(255), 2.2);
        }
        if m.self_mute {
            let dot = PathBuilder::from_circle(cx + 8.0, cy + 8.0, 4.5).unwrap();
            fill(pm, &dot, RED.color(255));
            stroke(pm, &dot, if selected { BLURPLE.color(255) } else { TILE.color(255) }, 1.6);
        }

        // Volume (texte)
        let small = self.fonts.semibold.clone();
        let vol = if m.local_mute { "MUET".to_string() } else { format!("{} %", m.volume) };
        let vol_col = if m.local_mute { RED } else if selected { WHITE } else { MUTED };
        let vw = text_width(&small, 11.5, &vol);
        let rx = x + w - 12.0;
        draw_text(pm, &small, 11.5, rx - vw, y + 19.0, vol_col.color(255), &vol);

        // Nom
        let font = self.fonts.semibold.clone();
        let nx = cx + r + 9.0;
        let name = ellipsize(&font, 13.5, &m.name, rx - vw - nx - 8.0);
        draw_text(pm, &font, 13.5, nx, y + 19.5, (if selected { WHITE } else { TEXT }).color(255), &name);

        // Barre de volume 0..200 % avec repère à 100 %
        let (bx, bw, by) = (nx, rx - nx, y + h - 8.0);
        if let Some(track) = rounded(bx, by, bw, 3.0, 1.5) {
            fill(pm, &track, if selected { WHITE.color(70) } else { Rgb(48, 52, 64).color(255) });
        }
        let frac = (m.volume.clamp(0, 200) as f32) / 200.0;
        if frac > 0.0 {
            if let Some(bar) = rounded(bx, by, (bw * frac).max(3.0), 3.0, 1.5) {
                let c = if m.local_mute { RED } else if selected { WHITE } else if m.speaking { SPEAK } else { BLURPLE };
                fill(pm, &bar, c.color(255));
            }
        }
        fill_box(pm, bx + bw / 2.0 - 0.75, by - 1.5, 1.5, 6.0, if selected { BLURPLE.color(255) } else { MUTED.color(255) });

        // Flèches s'il y a d'autres membres hors écran
        let ac = if selected { WHITE.color(255) } else { MUTED.color(255) };
        if above {
            tri(pm, x + w - 6.0, y + 3.0, x + w - 10.0, y + 8.0, x + w - 2.0, y + 8.0, ac);
        }
        if below {
            tri(pm, x + w - 6.0, y + h - 3.0, x + w - 10.0, y + h - 8.0, x + w - 2.0, y + h - 8.0, ac);
        }
    }

    fn draw_discord_placeholder(&mut self, pm: &mut Pixmap, msg: &str, x0: f32, y0: f32, x1: f32, y1: f32) {
        if let Some(p) = rounded(x0 + 0.5, y0 + 3.5, x1 - x0 - 1.0, y1 - y0 - 7.0, 9.0) {
            stroke_dashed(pm, &p, Rgb(52, 57, 72).color(255));
        }
        let cx = (x0 + x1) / 2.0;
        let cy = (y0 + y1) / 2.0;
        // Petit logo « bulle »
        if let Some(c) = PathBuilder::from_circle(cx, cy - 12.0, 9.0) {
            fill(pm, &c, BLURPLE.color(60));
        }
        let font = self.fonts.medium.clone();
        let txt = ellipsize(&font, 13.0, msg, x1 - x0 - 20.0);
        let tw = text_width(&font, 13.0, &txt);
        draw_text(pm, &font, 13.0, cx - tw / 2.0, cy + 14.0, MUTED.mix(WHITE, 0.2).color(255), &txt);
        let b = self.fonts.bold.clone();
        text_centered(pm, &b, 10.0, cx, cy - 12.0, Rgb(186, 192, 255), "D");
    }

    fn draw_strip(&mut self, pm: &mut Pixmap, title: &str, index: usize, count: usize, accent: Rgb) {
        let x = W as f32 - STRIP_W;
        fill_box(pm, x, 10.0, 1.0, H as f32 - 20.0, Rgb(34, 37, 47).color(255));

        // Pagination en bas : la page active est une pilule allongée
        let dots = count.min(8);
        let dot = 6.0;
        let gap = 5.0;
        let active_len = 16.0;
        let total_h = if dots > 1 { (dots - 1) as f32 * (dot + gap) + active_len } else { 0.0 };
        let mut cy = H as f32 - 12.0 - total_h;
        let cx = x + STRIP_W / 2.0 + 0.5;
        if dots > 1 {
            for i in 0..dots {
                let active = i == index.min(dots - 1);
                let len = if active { active_len } else { dot };
                if let Some(p) = rounded(cx - dot / 2.0, cy, dot, len, dot / 2.0) {
                    fill(pm, &p, if active { accent.color(255) } else { Rgb(62, 66, 80).color(255) });
                }
                cy += len + gap;
            }
        }

        // Nom de la page à la verticale, centré dans l'espace au-dessus des points
        let avail = H as f32 - 20.0 - if dots > 1 { total_h + 14.0 } else { 0.0 };
        let font = self.fonts.bold.clone();
        let upper = title.to_uppercase();
        let size = 11.5;
        let txt = ellipsize_spaced(&font, size, &upper, avail - 8.0, 1.2);
        let tw = text_width_spaced(&font, size, &txt, 1.2);
        let mut tmp = Pixmap::new((tw.ceil() as u32 + 4).max(4), 18).unwrap();
        draw_text_spaced(&mut tmp, &font, size, 2.0, 13.0, TEXT.color(255), &txt, 1.2);
        let center_y = 10.0 + avail / 2.0;
        let t = Transform::from_translate(cx - 9.0, center_y + tmp.width() as f32 / 2.0).pre_rotate(-90.0);
        pm.draw_pixmap(0, 0, tmp.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() }, t, None);
    }

    fn icon(&mut self, name: Option<&str>) -> Option<&Pixmap> {
        let name = name?.trim();
        if name.is_empty() {
            return None;
        }
        if !self.icons.contains_key(name) {
            let p = std::path::Path::new(name);
            let path = if p.is_absolute() {
                p.to_path_buf()
            } else {
                let rel = name.trim_start_matches("icons/").trim_start_matches("icons\\");
                self.icons_dir.join(rel)
            };
            let pm = load_icon(&path);
            if pm.is_none() {
                log::warn!("Icône illisible ou introuvable : {}", path.display());
            }
            self.icons.insert(name.to_string(), pm);
        }
        self.icons.get(name).and_then(|o| o.as_ref())
    }
}

pub fn load_icon(path: &std::path::Path) -> Option<Pixmap> {
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    // On réduit d'abord les grandes images pour un rendu net en 24 px.
    let img = if img.width() > 96 || img.height() > 96 {
        image::imageops::resize(&img, 96, 96 * img.height() / img.width().max(1), image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let mut pm = Pixmap::new(img.width(), img.height())?;
    for (dst, src) in pm.pixels_mut().iter_mut().zip(img.pixels()) {
        *dst = ColorU8::from_rgba(src[0], src[1], src[2], src[3]).premultiply();
    }
    Some(pm)
}

/// Format attendu par le FIP : BGR 24 bits, lignes de bas en haut.
pub fn to_fip_bgr(pm: &Pixmap) -> Vec<u8> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let data = pm.data();
    let mut out = Vec::with_capacity(w * h * 3);
    for y in (0..h).rev() {
        let row = &data[y * w * 4..(y + 1) * w * 4];
        for px in row.chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0]]);
        }
    }
    out
}

// ───────────────────────── Primitives ─────────────────────────

fn tile_rect(row: usize, right: f32) -> (f32, f32, f32, f32) {
    let x = 4.0;
    let y = row as f32 * ROW_H + 3.0;
    (x, y, right - x, ROW_H - 6.0)
}

#[derive(Clone, Copy)]
enum Hint {
    Chevron,
    External,
    Keyboard,
}

fn action_hint(a: Option<&Action>) -> Option<Hint> {
    match a? {
        Action::Page { .. } => Some(Hint::Chevron),
        Action::Url { .. } | Action::Run { .. } => Some(Hint::External),
        Action::Keys { .. } | Action::Text { .. } => Some(Hint::Keyboard),
        _ => None,
    }
}

fn draw_glyph_hint(pm: &mut Pixmap, h: Hint, x: f32, cy: f32, c: Color) {
    let mut pb = PathBuilder::new();
    match h {
        Hint::Chevron => {
            pb.move_to(x + 2.0, cy - 4.5);
            pb.line_to(x + 6.5, cy);
            pb.line_to(x + 2.0, cy + 4.5);
        }
        Hint::External => {
            pb.move_to(x + 1.0, cy + 4.5);
            pb.line_to(x + 7.5, cy - 2.0);
            pb.move_to(x + 3.0, cy - 3.5);
            pb.line_to(x + 7.5, cy - 3.5);
            pb.line_to(x + 7.5, cy + 1.0);
        }
        Hint::Keyboard => {
            // Petit « ⌘-like » : trois points en ligne
            for i in 0..3 {
                if let Some(c2) = PathBuilder::from_circle(x + 1.5 + i as f32 * 3.0, cy, 1.1) {
                    fill(pm, &c2, c);
                }
            }
            return;
        }
    }
    if let Some(p) = pb.finish() {
        let mut s = Stroke { width: 1.6, ..Default::default() };
        s.line_cap = LineCap::Round;
        s.line_join = LineJoin::Round;
        pm.stroke_path(&p, &solid(c), &s, Transform::identity(), None);
    }
}

/// Petit pictogramme du type de sortie audio, centré sur (cx, cy).
fn draw_device_glyph(pm: &mut Pixmap, kind: &str, cx: f32, cy: f32, c: Color) {
    let mut s = Stroke { width: 1.6, ..Default::default() };
    s.line_cap = LineCap::Round;
    s.line_join = LineJoin::Round;
    let mut pb = PathBuilder::new();
    match kind {
        "headphones" | "headset" => {
            pb.move_to(cx - 6.5, cy + 3.0);
            pb.line_to(cx - 6.5, cy);
            pb.cubic_to(cx - 6.5, cy - 8.5, cx + 6.5, cy - 8.5, cx + 6.5, cy);
            pb.line_to(cx + 6.5, cy + 3.0);
            for side in [-1.0f32, 1.0] {
                if let Some(r) = rounded(cx + side * 6.5 - 2.0, cy + 0.5, 4.0, 6.0, 1.5) {
                    fill(pm, &r, c);
                }
            }
            if kind == "headset" {
                pb.move_to(cx - 6.0, cy + 6.0);
                pb.quad_to(cx - 4.0, cy + 8.5, cx, cy + 8.0);
            }
        }
        "hdmi" => {
            if let Some(r) = rounded(cx - 7.5, cy - 6.0, 15.0, 10.0, 1.5) {
                pm.stroke_path(&r, &solid(c), &s, Transform::identity(), None);
            }
            pb.move_to(cx - 3.5, cy + 7.0);
            pb.line_to(cx + 3.5, cy + 7.0);
        }
        _ => {
            // Haut-parleur : caisse, pavillon et ondes
            pb.move_to(cx - 7.0, cy - 2.5);
            pb.line_to(cx - 4.0, cy - 2.5);
            pb.line_to(cx, cy - 6.0);
            pb.line_to(cx, cy + 6.0);
            pb.line_to(cx - 4.0, cy + 2.5);
            pb.line_to(cx - 7.0, cy + 2.5);
            pb.close();
            pb.move_to(cx + 3.0, cy - 3.0);
            pb.quad_to(cx + 5.0, cy, cx + 3.0, cy + 3.0);
            pb.move_to(cx + 5.5, cy - 5.5);
            pb.quad_to(cx + 9.0, cy, cx + 5.5, cy + 5.5);
        }
    }
    if let Some(p) = pb.finish() {
        pm.stroke_path(&p, &solid(c), &s, Transform::identity(), None);
    }
}

fn solid(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

fn fill_box(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: Color) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        fill(pm, &PathBuilder::from_rect(r), c);
    }
}

fn fill(pm: &mut Pixmap, p: &Path, c: Color) {
    pm.fill_path(p, &solid(c), FillRule::Winding, Transform::identity(), None);
}

fn fill_gradient(pm: &mut Pixmap, p: &Path, y0: f32, y1: f32, top: Rgb, bottom: Rgb) {
    match LinearGradient::new(
        Point::from_xy(0.0, y0),
        Point::from_xy(0.0, y1),
        vec![GradientStop::new(0.0, top.color(255)), GradientStop::new(1.0, bottom.color(255))],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        Some(sh) => {
            let paint = Paint { shader: sh, anti_alias: true, ..Default::default() };
            pm.fill_path(p, &paint, FillRule::Winding, Transform::identity(), None);
        }
        None => fill(pm, p, top.color(255)),
    }
}

fn stroke(pm: &mut Pixmap, p: &Path, c: Color, w: f32) {
    let s = Stroke { width: w, ..Default::default() };
    pm.stroke_path(p, &solid(c), &s, Transform::identity(), None);
}

fn stroke_dashed(pm: &mut Pixmap, p: &Path, c: Color) {
    let s = Stroke { width: 1.0, dash: StrokeDash::new(vec![4.0, 4.0], 0.0), ..Default::default() };
    pm.stroke_path(p, &solid(c), &s, Transform::identity(), None);
}

fn tri(pm: &mut Pixmap, x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, c: Color) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    pb.line_to(x2, y2);
    pb.close();
    if let Some(p) = pb.finish() {
        fill(pm, &p, c);
    }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

// ───────────────────────── Texte ─────────────────────────

fn text_width(font: &FontRef, size: f32, s: &str) -> f32 {
    text_width_spaced(font, size, s, 0.0)
}

fn text_width_spaced(font: &FontRef, size: f32, s: &str, spacing: f32) -> f32 {
    let sf = font.as_scaled(PxScale::from(size));
    let mut w = 0.0;
    let mut prev = None;
    for c in s.chars() {
        let g = font.glyph_id(c);
        if let Some(p) = prev {
            w += sf.kern(p, g) + spacing;
        }
        w += sf.h_advance(g);
        prev = Some(g);
    }
    w
}

fn ellipsize(font: &FontRef, size: f32, s: &str, max_w: f32) -> String {
    ellipsize_spaced(font, size, s, max_w, 0.0)
}

fn ellipsize_spaced(font: &FontRef, size: f32, s: &str, max_w: f32, spacing: f32) -> String {
    if text_width_spaced(font, size, s, spacing) <= max_w {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>().trim_end().to_string() + "…";
        if text_width_spaced(font, size, &t, spacing) <= max_w {
            return t;
        }
    }
    "…".into()
}

fn draw_text(pm: &mut Pixmap, font: &FontRef, size: f32, x: f32, baseline: f32, color: Color, s: &str) {
    draw_text_spaced(pm, font, size, x, baseline, color, s, 0.0)
}

fn draw_text_spaced(pm: &mut Pixmap, font: &FontRef, size: f32, x: f32, baseline: f32, color: Color, s: &str, spacing: f32) {
    let scale = PxScale::from(size);
    let sf = font.as_scaled(scale);
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let c = color.premultiply().to_color_u8();
    let (cr, cg, cb, ca) = (c.red() as f32, c.green() as f32, c.blue() as f32, c.alpha() as f32);
    let data = pm.data_mut();
    let mut caret = x;
    let mut prev = None;
    for ch in s.chars() {
        let gid = font.glyph_id(ch);
        if let Some(p) = prev {
            caret += sf.kern(p, gid) + spacing;
        }
        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(caret, baseline));
        caret += sf.h_advance(gid);
        prev = Some(gid);
        let Some(og) = font.outline_glyph(glyph) else { continue };
        let b = og.px_bounds();
        og.draw(|gx, gy, cov| {
            let px = b.min.x as i32 + gx as i32;
            let py = b.min.y as i32 + gy as i32;
            if px < 0 || py < 0 || px >= w || py >= h {
                return;
            }
            let i = (py * w + px) as usize * 4;
            let a = cov.clamp(0.0, 1.0);
            let inv = 1.0 - a * ca / 255.0;
            data[i] = (cr * a + data[i] as f32 * inv).round().min(255.0) as u8;
            data[i + 1] = (cg * a + data[i + 1] as f32 * inv).round().min(255.0) as u8;
            data[i + 2] = (cb * a + data[i + 2] as f32 * inv).round().min(255.0) as u8;
            data[i + 3] = (ca * a + data[i + 3] as f32 * inv).round().min(255.0) as u8;
        });
    }
}

/// Texte centré verticalement sur `cy` (d'après la hauteur des capitales).
fn text_vcenter(pm: &mut Pixmap, font: &FontRef, size: f32, x: f32, cy: f32, color: Color, s: &str) {
    let cap = cap_height(font, size);
    draw_text(pm, font, size, x, (cy + cap / 2.0).round(), color, s);
}

fn text_centered(pm: &mut Pixmap, font: &FontRef, size: f32, cx: f32, cy: f32, color: Rgb, s: &str) {
    let w = text_width(font, size, s);
    text_vcenter(pm, font, size, cx - w / 2.0, cy, color.color(255), s);
}

fn cap_height(font: &FontRef, size: f32) -> f32 {
    let g = font.glyph_id('H').with_scale(PxScale::from(size));
    font.outline_glyph(g).map(|o| o.px_bounds().height()).unwrap_or(size * 0.7)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_default_pages() {
        let cfg = DeckConfig::default_config();
        let snap = DiscordSnapshot::disabled();
        let mut r = Renderer::new(std::env::temp_dir());
        let out = std::env::var("FLIPDECK_RENDER_OUT").ok();
        let deck = &cfg.decks[0];
        for i in 0..deck.pages.len() {
            let (pm, _) = r.render(&Frame { cfg: &cfg, deck, page_index: i, pressed_row: if i == 0 { Some(1) } else { None }, discord: &snap, selected_member: None, highlight_row: None, metrics: &Metrics::default(), audio: &AudioSnapshot::default(), audio_offset: 0 });
            assert_eq!(to_fip_bgr(&pm).len(), 320 * 240 * 3);
            if let Some(dir) = &out {
                pm.save_png(format!("{dir}/page{i}.png")).unwrap();
            }
        }
        // Page Discord avec des membres
        let mut snap = DiscordSnapshot::disabled();
        snap.status = DiscordStatus::Ready;
        snap.channel_name = Some("le Bar".into());
        snap.self_mute = true;
        for (i, n) in ["Alice", "Bob le bricoleur", "Chloé", "Damien", "Eve"].iter().enumerate() {
            snap.members.push(VoiceMember { id: i.to_string(), name: n.to_string(), volume: [100, 140, 60, 100, 0][i], local_mute: i == 4, self_mute: i == 2, speaking: i == 1 });
        }
        let (pm, _) = r.render(&Frame { cfg: &cfg, deck, page_index: 1, pressed_row: None, discord: &snap, selected_member: Some("1"), highlight_row: None, metrics: &Metrics::default(), audio: &AudioSnapshot::default(), audio_offset: 0 });
        if let Some(dir) = &out {
            pm.save_png(format!("{dir}/discord.png")).unwrap();
        }

        // Page système avec des mesures fictives
        let mut m = Metrics { cpu: Some(37.0), ram_used: 21 << 30, ram_total: 32 << 30, gpu: Some(93.0), gpu_name: Some("NVIDIA GeForce RTX 3080".into()),
            vram_used: Some(9 << 30), vram_total: Some(10 << 30), net_down: 3_400_000.0, net_up: 220_000.0, disk_free: 412 << 30, disk_total: 1000 << 30, ..Default::default() };
        for i in 0..60 {
            let t = i as f32 / 6.0;
            m.history.entry("cpu").or_default().push_back(0.3 + 0.2 * t.sin());
            m.history.entry("ram").or_default().push_back(0.66);
            m.history.entry("gpu").or_default().push_back((0.6 + 0.35 * (t * 0.7).cos()).clamp(0.0, 1.0));
            m.history.entry("vram").or_default().push_back(0.9);
            m.history.entry("net").or_default().push_back(1_000_000.0 * (1.0 + (t * 1.3).sin()));
        }
        let mut sys = cfg.clone();
        let page = &mut sys.decks[0].pages[0];
        page.name = "Système".into();
        for (b, id) in page.buttons.iter_mut().zip(["cpu", "ram", "gpu", "vram", "net", "clock"]) {
            *b = crate::config::Button { metric: Some(id.into()), ..Default::default() };
        }
        let (pm, _) = r.render(&Frame { cfg: &sys, deck: &sys.decks[0], page_index: 0, pressed_row: None, discord: &snap, selected_member: None, highlight_row: None, metrics: &m, audio: &AudioSnapshot::default(), audio_offset: 0 });
        if let Some(dir) = &out {
            pm.save_png(format!("{dir}/system.png")).unwrap();
        }

        // Page Son : trois sorties, la deuxième par défaut, un bouton de bascule en bas
        let dev = |id: &str, name: &str, detail: &str, kind: &str, on: bool| AudioDevice { id: id.into(), name: name.into(), detail: detail.into(), kind: kind.into(), is_default: on };
        let audio = AudioSnapshot {
            available: true,
            devices: vec![
                dev("a", "Haut-parleurs", "Realtek(R) Audio", "speakers", false),
                dev("b", "Casque", "SteelSeries Arctis 7", "headset", true),
                dev("c", "LG TV", "NVIDIA High Definition Audio", "hdmi", false),
                dev("d", "Écouteurs", "AirPods Pro", "headphones", false),
            ],
            volume: Some(0.62),
            muted: false,
        };
        let mut son = cfg.clone();
        let page = &mut son.decks[0].pages[0];
        page.name = "Son".into();
        page.kind = PageKind::Audio;
        for b in page.buttons.iter_mut() {
            *b = Button::default();
        }
        page.buttons[5] = Button { label: None, color: Some("#3B9CFF".into()), action: Some(Action::Audio { command: "toggle".into(), devices: vec!["a".into(), "b".into()] }), ..Default::default() };
        let (pm, dynamic) = r.render(&Frame { cfg: &son, deck: &son.decks[0], page_index: 0, pressed_row: None, discord: &snap, selected_member: None, highlight_row: None, metrics: &m, audio: &audio, audio_offset: 0 });
        assert_eq!(dynamic, [true, true, true, true, false, false]);
        if let Some(dir) = &out {
            pm.save_png(format!("{dir}/son.png")).unwrap();
        }
    }
}
