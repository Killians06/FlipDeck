//! Modèle de configuration : pages de 6 boutons, molettes, Discord.
//! Le fichier est lu en JSON tolérant (commentaires et virgules finales acceptés),
//! ce qui permet d'importer directement un `config.json` de l'ancien FipDeck.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const ROWS: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeckConfig {
    /// Un deck par Flight Instrument Panel, chacun avec ses pages et ses molettes.
    #[serde(default)]
    pub decks: Vec<Deck>,
    /// Ancien format (un seul FIP) : repris dans le premier deck au chargement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knobs: Option<Knobs>,
    #[serde(default)]
    pub discord: DiscordConfig,
    #[serde(default)]
    pub display: DisplayConfig,
    #[serde(default)]
    pub updates: UpdatesConfig,
}

/// Les pages et molettes d'un FIP. Le FIP est reconnu par son numéro de série,
/// quel que soit le port USB.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    #[serde(default = "new_id")]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Numéro de série du FIP associé (None : pas encore associé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    #[serde(default)]
    pub pages: Vec<Page>,
    #[serde(default)]
    pub knobs: Knobs,
}

impl Deck {
    pub fn new(name: String) -> Self {
        Deck { id: new_id(), name, serial: None, pages: vec![], knobs: Knobs::default() }
    }

    /// Index de page visé par "next", "prev", un numéro (1..) ou un nom.
    pub fn resolve_page(&self, current: usize, target: &str) -> usize {
        let n = self.pages.len().max(1);
        let t = target.trim().to_lowercase();
        match t.as_str() {
            "next" => (current + 1) % n,
            "prev" | "previous" => (current + n - 1) % n,
            _ => {
                if let Ok(i) = t.parse::<usize>() {
                    i.clamp(1, n) - 1
                } else {
                    self.pages
                        .iter()
                        .position(|p| p.name.to_lowercase() == t || p.id == target)
                        .unwrap_or(current)
                }
            }
        }
    }

    fn normalize(&mut self, seen: &mut std::collections::HashSet<String>) {
        if self.pages.is_empty() {
            self.pages.push(Page { id: new_id(), name: "Page 1".into(), kind: PageKind::Buttons, buttons: vec![] });
        }
        for p in &mut self.pages {
            p.buttons.truncate(ROWS);
            while p.buttons.len() < ROWS {
                p.buttons.push(Button::default());
            }
            if p.id.is_empty() || !seen.insert(p.id.clone()) {
                p.id = new_id();
                seen.insert(p.id.clone());
            }
        }
    }
}

/// Mises à jour depuis les releases GitHub (gérées par l'interface).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdatesConfig {
    /// "auto" : installe tout seul ; "ask" : propose ; "off" : ne vérifie pas.
    #[serde(default = "default_update_mode")]
    pub mode: String,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self { mode: default_update_mode() }
    }
}

fn default_update_mode() -> String {
    "ask".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    #[serde(default = "new_id")]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: PageKind,
    #[serde(default)]
    pub buttons: Vec<Button>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum PageKind {
    #[default]
    Buttons,
    Discord,
    /// Sorties audio du PC : une par ligne libre, appuyer la sélectionne.
    Audio,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Button {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Nom d'un PNG du dossier `icons/` (ou chemin absolu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Couleur d'accent, ex. "#1DB954".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
    /// Information système affichée à la place du libellé : cpu, ram, gpu, vram, net, disk, clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<String>,
}

impl Button {
    pub fn is_empty(&self) -> bool {
        self.action.is_none() && self.metric.is_none() && self.label.as_deref().map_or(true, |l| l.trim().is_empty())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Action {
    /// Combinaison de touches : "CTRL+SHIFT+M", "WIN+D", "F13"
    Keys { keys: String },
    /// playpause | next | prev | stop | mute | volup | voldown
    Media { media: String },
    /// Programme, fichier ou dossier (variables %ENV% développées)
    Run {
        path: String,
        #[serde(default)]
        args: String,
    },
    Url { url: String },
    /// Texte tapé caractère par caractère (Unicode)
    Text { text: String },
    /// "next" | "prev" | numéro (à partir de 1) | nom de page.
    /// `deck` : id du deck (FIP) visé, "all" pour tous ; absent = le FIP où l'action a lieu.
    Page {
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deck: Option<String>,
    },
    /// Suite d'actions avec une pause entre chaque étape
    Multi {
        #[serde(default, rename = "delayMs")]
        delay_ms: u64,
        #[serde(default)]
        steps: Vec<Action>,
    },
    /// mute (mon micro) | deaf (sourdine) | muteuser (personne sélectionnée)
    Discord { command: String },
    /// Sortie audio. `command` : "toggle" (bascule entre `devices`), "set" (`devices[0]`),
    /// "next" (sortie suivante). `devices` : identifiants Windows des sorties.
    Audio {
        command: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        devices: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Knobs {
    #[serde(default = "default_left")]
    pub left: Knob,
    #[serde(default = "default_right")]
    pub right: Knob,
}

impl Default for Knobs {
    fn default() -> Self {
        Self { left: default_left(), right: default_right() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Knob {
    #[serde(default)]
    pub clockwise: Option<Action>,
    #[serde(default)]
    pub counter_clockwise: Option<Action>,
}

fn default_left() -> Knob {
    Knob {
        clockwise: Some(Action::Page { target: "next".into(), deck: None }),
        counter_clockwise: Some(Action::Page { target: "prev".into(), deck: None }),
    }
}

fn default_right() -> Knob {
    Knob {
        clockwise: Some(Action::Media { media: "volup".into() }),
        counter_clockwise: Some(Action::Media { media: "voldown".into() }),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiscordConfig {
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub client_secret: String,
    #[serde(default = "default_redirect")]
    pub redirect_uri: String,
    #[serde(default = "default_step")]
    pub volume_step: i32,
}

impl Default for DiscordConfig {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            client_secret: String::new(),
            redirect_uri: default_redirect(),
            volume_step: default_step(),
        }
    }
}

impl DiscordConfig {
    pub fn is_configured(&self) -> bool {
        !self.client_id.trim().is_empty() && !self.client_secret.trim().is_empty()
    }
}

fn default_redirect() -> String {
    "http://localhost".into()
}
fn default_step() -> i32 {
    5
}

/// Apparence de l'écran du FIP.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DisplayConfig {
    /// Couleur d'accent par défaut des boutons.
    #[serde(default = "default_accent")]
    pub accent: String,
    /// Affiche la bande latérale (nom de page + pagination).
    #[serde(default = "yes")]
    pub show_strip: bool,
    /// Flèches haut/bas du FIP : "pages" = pages de FlipDeck (on ne quitte jamais FlipDeck),
    /// "system" = comportement du driver (bascule vers les autres applis / écrans Saitek).
    #[serde(default = "default_arrows")]
    pub arrows: String,
}

impl DisplayConfig {
    pub fn arrows_capture(&self) -> bool {
        self.arrows != "system"
    }
}

fn default_arrows() -> String {
    "pages".into()
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self { accent: default_accent(), show_strip: true, arrows: default_arrows() }
    }
}

fn default_accent() -> String {
    "#7C5CFF".into()
}
fn yes() -> bool {
    true
}

/// Retire les commentaires `//` et `/* */` et les virgules finales, hors chaînes.
pub fn relaxed_json(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < b.len() {
                out.push(b[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
                i += 1;
            }
            '/' if b.get(i + 1) == Some(&'/') => {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            }
            '/' if b.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            ',' => {
                // Virgule finale : la suite (hors espaces) ferme un objet ou un tableau
                let mut j = i + 1;
                loop {
                    while j < b.len() && b[j].is_whitespace() {
                        j += 1;
                    }
                    if b.get(j) == Some(&'/') && b.get(j + 1) == Some(&'/') {
                        while j < b.len() && b[j] != '\n' {
                            j += 1;
                        }
                        continue;
                    }
                    if b.get(j) == Some(&'/') && b.get(j + 1) == Some(&'*') {
                        j += 2;
                        while j + 1 < b.len() && !(b[j] == '*' && b[j + 1] == '/') {
                            j += 1;
                        }
                        j += 2;
                        continue;
                    }
                    break;
                }
                if !matches!(b.get(j), Some('}') | Some(']')) {
                    out.push(c);
                }
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..10].to_string()
}

pub const DEFAULT_CONFIG: &str = include_str!("../default_config.json");

impl DeckConfig {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut cfg: DeckConfig = serde_json::from_str(&relaxed_json(text))?;
        cfg.normalize();
        Ok(cfg)
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(text.trim_start_matches('\u{feff}'))
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        // Écriture atomique : le watcher ne voit jamais un fichier à moitié écrit.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn default_config() -> Self {
        Self::parse(DEFAULT_CONFIG).expect("default_config.json invalide")
    }

    /// Toujours au moins une page, toujours 6 boutons par page, ids uniques.
    pub fn normalize(&mut self) {
        // Ancien format : les pages et molettes à la racine deviennent le premier deck.
        if !self.pages.is_empty() || self.knobs.is_some() {
            let mut d = Deck::new("FIP 1".into());
            d.pages = std::mem::take(&mut self.pages);
            d.knobs = self.knobs.take().unwrap_or_default();
            self.decks.insert(0, d);
        }
        if self.decks.is_empty() {
            self.decks.push(Deck::new("FIP 1".into()));
        }
        let mut seen = std::collections::HashSet::new();
        let mut deck_ids = std::collections::HashSet::new();
        let mut serials = std::collections::HashSet::new();
        for (i, d) in self.decks.iter_mut().enumerate() {
            if d.id.is_empty() || !deck_ids.insert(d.id.clone()) {
                d.id = new_id();
                deck_ids.insert(d.id.clone());
            }
            if d.name.trim().is_empty() {
                d.name = format!("FIP {}", i + 1);
            }
            // Un même FIP ne peut pas être associé à deux decks.
            if let Some(s) = &d.serial {
                if s.is_empty() || !serials.insert(s.clone()) {
                    d.serial = None;
                }
            }
            d.normalize(&mut seen);
        }
        if self.discord.volume_step <= 0 {
            self.discord.volume_step = default_step();
        }
    }

    pub fn deck(&self, id: &str) -> Option<&Deck> {
        self.decks.iter().find(|d| d.id == id)
    }

    /// Deck associé à ce numéro de série, sinon le premier deck libre. `None` : il faut en créer un.
    pub fn deck_for_serial(&self, serial: &str) -> Option<&Deck> {
        self.decks
            .iter()
            .find(|d| d.serial.as_deref() == Some(serial))
            .or_else(|| self.decks.iter().find(|d| d.serial.is_none()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_parses() {
        let c = DeckConfig::default_config();
        assert_eq!(c.decks.len(), 1);
        assert!(c.decks[0].pages.len() >= 2);
        assert!(c.decks[0].pages.iter().all(|p| p.buttons.len() == ROWS));
    }

    #[test]
    fn legacy_config_with_comments() {
        let txt = r#"{
          // commentaire
          "pages": [{ "name": "A", "buttons": [ {}, { "label": "x", "action": { "type": "multi", "delayMs": 50, "steps": [{ "type": "keys", "keys": "WIN+D" }] } } ] }],
          "discord": { "clientId": "1", "clientSecret": "2", "volumeStep": 10 },
        }"#;
        let c = DeckConfig::parse(txt).unwrap();
        // Migration : les pages à la racine forment le premier deck, plus rien à la racine.
        assert!(c.pages.is_empty() && c.knobs.is_none());
        let d = &c.decks[0];
        assert_eq!(d.pages[0].buttons.len(), 6);
        assert!(d.pages[0].buttons[0].is_empty());
        assert!(matches!(d.pages[0].buttons[1].action, Some(Action::Multi { delay_ms: 50, .. })));
        assert_eq!(c.discord.volume_step, 10);
        assert_eq!(d.resolve_page(0, "next"), 0);
        // Une fois enregistrée puis relue, la config reste identique.
        let again = DeckConfig::parse(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(again, c);
    }

    #[test]
    fn decks_by_serial() {
        let txt = r#"{ "decks": [
          { "id": "a", "name": "Gauche", "serial": "S1", "pages": [{ "name": "P", "buttons": [
            { "label": "x", "action": { "type": "page", "target": "2", "deck": "b" } } ] }] },
          { "id": "b", "name": "Droite", "serial": "S1", "pages": [] },
          { "id": "c", "name": "", "pages": [] }
        ] }"#;
        let c = DeckConfig::parse(txt).unwrap();
        // Numéro de série en double : le second deck est désassocié.
        assert_eq!(c.decks[1].serial, None);
        assert_eq!(c.decks[2].name, "FIP 3");
        assert_eq!(c.deck_for_serial("S1").unwrap().id, "a");
        assert_eq!(c.deck_for_serial("S9").unwrap().id, "b");
        assert!(matches!(&c.decks[0].pages[0].buttons[0].action, Some(Action::Page { deck: Some(d), .. }) if d == "b"));
    }

    #[test]
    fn relaxed_keeps_strings() {
        let t = relaxed_json(r#"{ "a": "http://x // pas un commentaire", /* bloc */ "b": [1, 2,], "c": "\\\"", }"#);
        let v: serde_json::Value = serde_json::from_str(&t).unwrap();
        assert_eq!(v["a"], "http://x // pas un commentaire");
        assert_eq!(v["b"].as_array().unwrap().len(), 2);
    }
}
