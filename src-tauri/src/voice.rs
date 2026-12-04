//! État vocal Discord publié (sans dépendance à Tauri) et répartition à l'écran.

use serde::Serialize;

// ───────────────────────── État publié ─────────────────────────

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceMember {
    pub id: String,
    pub name: String,
    /// 0 à 200 %
    pub volume: i32,
    /// Coupé localement par moi
    pub local_mute: bool,
    /// La personne a coupé son micro
    pub self_mute: bool,
    pub speaking: bool,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DiscordStatus {
    Disabled,
    Connecting,
    NotRunning,
    Authorizing,
    Error,
    Ready,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordSnapshot {
    pub status: DiscordStatus,
    pub message: Option<String>,
    pub user_name: Option<String>,
    pub channel_name: Option<String>,
    pub members: Vec<VoiceMember>,
    pub self_mute: bool,
    pub self_deaf: bool,
}

impl DiscordSnapshot {
    pub fn disabled() -> Self {
        Self {
            status: DiscordStatus::Disabled,
            message: Some("Discord non configuré".into()),
            user_name: None,
            channel_name: None,
            members: vec![],
            self_mute: false,
            self_deaf: false,
        }
    }
    pub fn in_channel(&self) -> bool {
        self.status == DiscordStatus::Ready && self.channel_name.is_some()
    }
    pub fn index_of(&self, id: Option<&str>) -> Option<usize> {
        let id = id?;
        self.members.iter().position(|m| m.id == id)
    }
}

// ───────────────────────── Répartition à l'écran ─────────────────────────

/// Sur une page Discord, les boutons configurés gardent leur ligne
/// et les lignes libres affichent les membres (fenêtre qui suit la sélection).
#[derive(Debug, Default, Clone)]
pub struct DiscordLayout {
    pub row_member: [Option<VoiceMember>; 6],
    pub more_above: bool,
    pub more_below: bool,
    pub first_free: Option<usize>,
    pub last_free: Option<usize>,
}

impl DiscordLayout {
    pub fn compute(page: &crate::config::Page, snap: &DiscordSnapshot, selected: Option<&str>) -> Self {
        let mut l = DiscordLayout::default();
        let free: Vec<usize> = (0..6).filter(|&r| page.buttons[r].is_empty()).collect();
        if free.is_empty() {
            return l;
        }
        l.first_free = free.first().copied();
        l.last_free = free.last().copied();
        if !snap.in_channel() {
            return l;
        }
        let members = &snap.members;
        let sel = snap.index_of(selected).unwrap_or(0) as isize;
        let n = free.len() as isize;
        let max_start = (members.len() as isize - n).max(0);
        let start = (sel - n / 2).clamp(0, max_start) as usize;
        for (i, &row) in free.iter().enumerate() {
            if let Some(m) = members.get(start + i) {
                l.row_member[row] = Some(m.clone());
            }
        }
        l.more_above = start > 0;
        l.more_below = start + free.len() < members.len();
        l
    }
}
