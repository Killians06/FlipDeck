//! Client RPC local de Discord (pipe `\\.\pipe\discord-ipc-N` sous Windows).
//! Suit le salon vocal courant, ses membres, qui parle, et règle le volume par personne.

use crate::config::DiscordConfig;
use anyhow::{anyhow, bail, Context, Result};
use parking_lot::{Mutex, RwLock};
pub use crate::voice::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::sync::{mpsc, oneshot};

struct State {
    status: DiscordStatus,
    message: Option<String>,
    self_id: Option<String>,
    user_name: Option<String>,
    channel_id: Option<String>,
    channel_name: Option<String>,
    members: Vec<VoiceMember>,
    self_mute: bool,
    self_deaf: bool,
}

impl State {
    fn new() -> Self {
        Self {
            status: DiscordStatus::Disabled,
            message: Some("Discord non configuré".into()),
            self_id: None,
            user_name: None,
            channel_id: None,
            channel_name: None,
            members: vec![],
            self_mute: false,
            self_deaf: false,
        }
    }
}

enum Cmd {
    Rpc(&'static str, Value),
}

struct Inner {
    state: Mutex<State>,
    snapshot: RwLock<Arc<DiscordSnapshot>>,
    on_change: Box<dyn Fn() + Send + Sync>,
    token_path: PathBuf,
}

impl Inner {
    fn publish(&self) {
        let snap = {
            let s = self.state.lock();
            DiscordSnapshot {
                status: s.status,
                message: s.message.clone(),
                user_name: s.user_name.clone(),
                channel_name: s.channel_name.clone(),
                members: s.members.clone(),
                self_mute: s.self_mute,
                self_deaf: s.self_deaf,
            }
        };
        *self.snapshot.write() = Arc::new(snap);
        (self.on_change)();
    }

    fn set_status(&self, status: DiscordStatus, message: Option<String>) {
        {
            let mut s = self.state.lock();
            s.status = status;
            s.message = message;
        }
        self.publish();
    }
}

// ───────────────────────── Service ─────────────────────────

pub struct DiscordService {
    inner: Arc<Inner>,
    running: Mutex<Option<Running>>,
}

struct Running {
    creds: (String, String, String),
    tx: mpsc::UnboundedSender<Cmd>,
    task: tauri::async_runtime::JoinHandle<()>,
}

impl DiscordService {
    pub fn new(token_path: PathBuf, on_change: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            inner: Arc::new(Inner {
                state: Mutex::new(State::new()),
                snapshot: RwLock::new(Arc::new(DiscordSnapshot::disabled())),
                on_change: Box::new(on_change),
                token_path,
            }),
            running: Mutex::new(None),
        }
    }

    pub fn snapshot(&self) -> Arc<DiscordSnapshot> {
        self.inner.snapshot.read().clone()
    }

    /// Démarre, redémarre (identifiants changés) ou arrête le client selon la config.
    pub fn configure(&self, cfg: &DiscordConfig) {
        let creds = (cfg.client_id.trim().to_string(), cfg.client_secret.trim().to_string(), cfg.redirect_uri.trim().to_string());
        let mut running = self.running.lock();
        if let Some(r) = running.as_ref() {
            if r.creds == creds && cfg.is_configured() {
                return;
            }
        }
        if let Some(r) = running.take() {
            r.task.abort();
            log::info!("Discord : arrêt du client");
        }
        {
            let mut s = self.inner.state.lock();
            *s = State::new();
        }
        if !cfg.is_configured() {
            log::info!("Discord : non configuré (clientId / clientSecret absents)");
            self.inner.publish();
            return;
        }
        let (tx, rx) = mpsc::unbounded_channel();
        let inner = self.inner.clone();
        let c = creds.clone();
        let task = tauri::async_runtime::spawn(async move { run(inner, c, rx).await });
        *running = Some(Running { creds, tx, task });
    }

    pub fn stop(&self) {
        if let Some(r) = self.running.lock().take() {
            r.task.abort();
        }
    }

    /// Oublie le jeton : la prochaine connexion redemandera l'autorisation.
    pub fn reset_auth(&self) {
        let _ = std::fs::remove_file(&self.inner.token_path);
        let creds = self.running.lock().as_ref().map(|r| r.creds.clone());
        if let Some((id, secret, redirect)) = creds {
            self.stop();
            self.configure(&DiscordConfig { client_id: id, client_secret: secret, redirect_uri: redirect, volume_step: 5 });
        }
    }

    fn send(&self, cmd: &'static str, args: Value) {
        if self.inner.state.lock().status != DiscordStatus::Ready {
            return;
        }
        if let Some(r) = self.running.lock().as_ref() {
            let _ = r.tx.send(Cmd::Rpc(cmd, args));
        }
    }

    pub fn set_volume(&self, user_id: &str, volume: i32) {
        let volume = volume.clamp(0, 200);
        {
            let mut s = self.inner.state.lock();
            let Some(m) = s.members.iter_mut().find(|m| m.id == user_id) else { return };
            m.volume = volume;
        }
        self.inner.publish();
        self.send("SET_USER_VOICE_SETTINGS", json!({ "user_id": user_id, "volume": volume }));
    }

    pub fn toggle_user_mute(&self, user_id: &str) {
        let mute = {
            let mut s = self.inner.state.lock();
            let Some(m) = s.members.iter_mut().find(|m| m.id == user_id) else { return };
            m.local_mute = !m.local_mute;
            m.local_mute
        };
        self.inner.publish();
        self.send("SET_USER_VOICE_SETTINGS", json!({ "user_id": user_id, "mute": mute }));
    }

    pub fn toggle_self_mute(&self) {
        let v = {
            let mut s = self.inner.state.lock();
            s.self_mute = !s.self_mute;
            s.self_mute
        };
        self.inner.publish();
        self.send("SET_VOICE_SETTINGS", json!({ "mute": v }));
    }

    pub fn toggle_self_deaf(&self) {
        let v = {
            let mut s = self.inner.state.lock();
            s.self_deaf = !s.self_deaf;
            s.self_deaf
        };
        self.inner.publish();
        self.send("SET_VOICE_SETTINGS", json!({ "deaf": v }));
    }
}

// ───────────────────────── Connexion ─────────────────────────

trait Pipe: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Pipe for T {}
type BoxPipe = Box<dyn Pipe>;

async fn connect_pipe() -> Option<BoxPipe> {
    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ClientOptions;
        for i in 0..10 {
            if let Ok(c) = ClientOptions::new().open(format!(r"\\.\pipe\discord-ipc-{i}")) {
                return Some(Box::new(c));
            }
        }
    }
    #[cfg(unix)]
    {
        let mut dirs: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .iter()
            .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
            .collect();
        dirs.push(PathBuf::from("/tmp"));
        for d in dirs {
            for i in 0..10 {
                if let Ok(s) = tokio::net::UnixStream::connect(d.join(format!("discord-ipc-{i}"))).await {
                    return Some(Box::new(s));
                }
            }
        }
    }
    None
}

type Pending = HashMap<String, oneshot::Sender<std::result::Result<Value, String>>>;

struct Conn {
    writer: tokio::sync::Mutex<WriteHalf<BoxPipe>>,
    pending: Mutex<Pending>,
    channel_lock: tokio::sync::Mutex<()>,
}

impl Conn {
    async fn write_frame(&self, op: u32, payload: &Value) -> Result<()> {
        let body = serde_json::to_vec(payload)?;
        let mut buf = Vec::with_capacity(8 + body.len());
        buf.extend_from_slice(&op.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(&body);
        let mut w = self.writer.lock().await;
        w.write_all(&buf).await?;
        w.flush().await?;
        Ok(())
    }

    async fn send(&self, cmd: &str, args: Value, evt: Option<&str>, timeout: Duration) -> Result<Value> {
        let nonce = uuid::Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(nonce.clone(), tx);
        let mut msg = json!({ "cmd": cmd, "args": args, "nonce": nonce });
        if let Some(e) = evt {
            msg["evt"] = json!(e);
        }
        let res = async {
            self.write_frame(1, &msg).await?;
            match tokio::time::timeout(timeout, rx).await {
                Err(_) => bail!("{cmd} : pas de réponse de Discord"),
                Ok(Err(_)) => bail!("connexion Discord perdue"),
                Ok(Ok(Err(e))) => bail!("{e}"),
                Ok(Ok(Ok(v))) => Ok(v),
            }
        }
        .await;
        self.pending.lock().remove(&nonce);
        res
    }

    async fn call(&self, cmd: &str, args: Value) -> Result<Value> {
        self.send(cmd, args, None, Duration::from_secs(10)).await
    }

    async fn subscribe(&self, evt: &str, args: Value) -> Result<Value> {
        self.send("SUBSCRIBE", args, Some(evt), Duration::from_secs(10)).await
    }
}

async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> Result<(u32, Value)> {
    let mut header = [0u8; 8];
    r.read_exact(&mut header).await?;
    let op = u32::from_le_bytes(header[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    if len > 16 * 1024 * 1024 {
        bail!("trame Discord invalide ({len} octets)");
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).await?;
    let v = if len == 0 { Value::Null } else { serde_json::from_slice(&body)? };
    Ok((op, v))
}

async fn run(inner: Arc<Inner>, creds: (String, String, String), mut rx: mpsc::UnboundedReceiver<Cmd>) {
    loop {
        inner.set_status(DiscordStatus::Connecting, Some("Connexion à Discord…".into()));
        match session(&inner, &creds, &mut rx).await {
            Ok(true) => log::warn!("Discord : connexion fermée"),
            Ok(false) => inner.set_status(DiscordStatus::NotRunning, Some("Discord n'est pas lancé".into())),
            Err(e) => {
                log::warn!("Discord : {e:#}");
                inner.set_status(DiscordStatus::Error, Some(format!("{e:#}")));
            }
        }
        {
            let mut s = inner.state.lock();
            s.members.clear();
            s.channel_id = None;
            s.channel_name = None;
        }
        inner.publish();
        // On vide les commandes reçues pendant la coupure.
        tokio::time::sleep(Duration::from_secs(5)).await;
        while rx.try_recv().is_ok() {}
    }
}

/// Ok(false) : Discord pas lancé. Ok(true) : session terminée normalement.
async fn session(inner: &Arc<Inner>, creds: &(String, String, String), rx: &mut mpsc::UnboundedReceiver<Cmd>) -> Result<bool> {
    let Some(pipe) = connect_pipe().await else { return Ok(false) };
    let (mut rd, wr) = tokio::io::split(pipe);
    let conn = Arc::new(Conn {
        writer: tokio::sync::Mutex::new(wr),
        pending: Mutex::new(HashMap::new()),
        channel_lock: tokio::sync::Mutex::new(()),
    });

    conn.write_frame(0, &json!({ "v": 1, "client_id": creds.0 })).await?;
    let (op, ready) = tokio::time::timeout(Duration::from_secs(10), read_frame(&mut rd))
        .await
        .context("handshake Discord : pas de réponse")??;
    if op != 1 || ready["evt"] != "READY" {
        bail!("handshake refusé : {ready}");
    }
    log::info!("Discord : connecté au client");

    let mut reader = tokio::spawn(read_loop(rd, conn.clone(), inner.clone()));

    let setup = async {
        authenticate(inner, &conn, creds).await?;
        conn.subscribe("VOICE_CHANNEL_SELECT", json!({})).await?;
        conn.subscribe("VOICE_SETTINGS_UPDATE", json!({})).await?;
        let vs = conn.call("GET_VOICE_SETTINGS", json!({})).await?;
        {
            let mut s = inner.state.lock();
            s.self_mute = vs["mute"].as_bool().unwrap_or(false);
            s.self_deaf = vs["deaf"].as_bool().unwrap_or(false);
            s.status = DiscordStatus::Ready;
            s.message = None;
        }
        load_channel(&conn, inner).await?;
        anyhow::Ok(())
    };

    tokio::select! {
        r = setup => if let Err(e) = r { reader.abort(); return Err(e); },
        _ = &mut reader => return Ok(true),
    }

    loop {
        tokio::select! {
            _ = &mut reader => return Ok(true),
            cmd = rx.recv() => match cmd {
                Some(Cmd::Rpc(name, args)) => {
                    let c = conn.clone();
                    tokio::spawn(async move {
                        if let Err(e) = c.call(name, args).await {
                            log::warn!("Discord : {name} échoué ({e:#})");
                        }
                    });
                }
                None => { reader.abort(); return Ok(true); }
            }
        }
    }
}

async fn read_loop(mut rd: ReadHalf<BoxPipe>, conn: Arc<Conn>, inner: Arc<Inner>) {
    loop {
        let (op, msg) = match read_frame(&mut rd).await {
            Ok(f) => f,
            Err(_) => break,
        };
        match op {
            1 => dispatch(&conn, &inner, msg),
            2 => {
                log::warn!("Discord a fermé la connexion : {msg}");
                break;
            }
            3 => {
                let _ = conn.write_frame(4, &msg).await;
            }
            _ => {}
        }
    }
    conn.pending.lock().clear(); // les appels en attente échouent immédiatement
}

fn dispatch(conn: &Arc<Conn>, inner: &Arc<Inner>, msg: Value) {
    let cmd = msg["cmd"].as_str().unwrap_or_default();
    let evt = msg["evt"].as_str();
    if cmd == "DISPATCH" {
        if let Some(evt) = evt {
            log::debug!("Discord ← {evt}");
            handle_event(conn, inner, evt, &msg["data"]);
        }
        return;
    }
    if let Some(nonce) = msg["nonce"].as_str() {
        if let Some(tx) = conn.pending.lock().remove(nonce) {
            let res = if evt == Some("ERROR") {
                let d = &msg["data"];
                Err(format!("{} (code {})", d["message"].as_str().unwrap_or("erreur inconnue"), d["code"]))
            } else {
                Ok(msg["data"].clone())
            };
            let _ = tx.send(res);
        }
    }
}

// ───────────────────────── Authentification ─────────────────────────

const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "rpc.voice.write"];

#[derive(serde::Serialize, serde::Deserialize)]
struct Token {
    access_token: String,
    refresh_token: String,
    /// Horodatage Unix (secondes). L'ancien format (date ISO) est aussi accepté.
    #[serde(deserialize_with = "de_expiry")]
    expires_at: i64,
}

fn de_expiry<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<i64, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        Value::String(s) => chrono::DateTime::parse_from_rfc3339(&s).map(|t| t.timestamp()).unwrap_or(0),
        _ => 0,
    })
}
use serde::Deserialize as _;

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn load_token(inner: &Inner) -> Option<Token> {
    let text = std::fs::read_to_string(&inner.token_path).ok()?;
    serde_json::from_str(&text).ok()
}

async fn exchange(inner: &Inner, creds: &(String, String, String), mut form: Vec<(&str, String)>) -> Result<Token> {
    form.push(("client_id", creds.0.clone()));
    form.push(("client_secret", creds.1.clone()));
    let client = reqwest::Client::builder().timeout(Duration::from_secs(20)).build()?;
    let resp = client.post("https://discord.com/api/oauth2/token").form(&form).send().await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        bail!("échange OAuth2 refusé ({status}) : {body}");
    }
    let j: Value = serde_json::from_str(&body)?;
    let token = Token {
        access_token: j["access_token"].as_str().ok_or_else(|| anyhow!("access_token absent"))?.into(),
        refresh_token: j["refresh_token"].as_str().unwrap_or_default().into(),
        expires_at: now() + j["expires_in"].as_i64().unwrap_or(3600),
    };
    if let Some(dir) = inner.token_path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&inner.token_path, serde_json::to_string(&token)?)?;
    Ok(token)
}

async fn authenticate(inner: &Arc<Inner>, conn: &Conn, creds: &(String, String, String)) -> Result<()> {
    let mut token = load_token(inner);
    if let Some(t) = &token {
        if t.expires_at < now() + 300 {
            let refresh = t.refresh_token.clone();
            token = match exchange(inner, creds, vec![("grant_type", "refresh_token".into()), ("refresh_token", refresh)]).await {
                Ok(t) => Some(t),
                Err(e) => {
                    log::warn!("Discord : rafraîchissement du jeton échoué ({e:#})");
                    None
                }
            };
        }
    }
    if let Some(t) = token {
        match do_authenticate(inner, conn, &t.access_token).await {
            Ok(()) => return Ok(()),
            Err(e) => log::warn!("Discord : jeton enregistré refusé ({e:#}), nouvelle autorisation"),
        }
    }

    inner.set_status(DiscordStatus::Authorizing, Some("Valide l'autorisation dans Discord".into()));
    log::info!("Discord : demande d'autorisation (fenêtre dans le client Discord)…");
    let auth = conn
        .send("AUTHORIZE", json!({ "client_id": creds.0, "scopes": SCOPES }), None, Duration::from_secs(180))
        .await?;
    let code = auth["code"].as_str().ok_or_else(|| anyhow!("AUTHORIZE n'a pas renvoyé de code"))?.to_string();
    let mut form = vec![("grant_type", "authorization_code".to_string()), ("code", code)];
    if !creds.2.is_empty() {
        form.push(("redirect_uri", creds.2.clone()));
    }
    let t = exchange(inner, creds, form).await?;
    do_authenticate(inner, conn, &t.access_token).await
}

async fn do_authenticate(inner: &Arc<Inner>, conn: &Conn, access_token: &str) -> Result<()> {
    let res = conn.call("AUTHENTICATE", json!({ "access_token": access_token })).await?;
    let user = &res["user"];
    let name = str_of(&user["global_name"]).or_else(|| str_of(&user["username"]));
    log::info!("Discord : authentifié en tant que {}", name.as_deref().unwrap_or("?"));
    let mut s = inner.state.lock();
    s.self_id = str_of(&user["id"]);
    s.user_name = name;
    Ok(())
}

fn str_of(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

// ───────────────────────── Salon vocal ─────────────────────────

const CHANNEL_EVENTS: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];

async fn load_channel(conn: &Arc<Conn>, inner: &Arc<Inner>) -> Result<()> {
    let _guard = conn.channel_lock.lock().await;
    let old = inner.state.lock().channel_id.clone();
    if let Some(old) = old {
        for evt in CHANNEL_EVENTS {
            let _ = conn.send("UNSUBSCRIBE", json!({ "channel_id": old }), Some(evt), Duration::from_secs(5)).await;
        }
    }
    let ch = conn.call("GET_SELECTED_VOICE_CHANNEL", json!({})).await?;
    let channel_id = {
        let mut s = inner.state.lock();
        let previous: Vec<VoiceMember> = std::mem::take(&mut s.members);
        if ch.is_null() {
            s.channel_id = None;
            s.channel_name = None;
        } else {
            s.channel_id = str_of(&ch["id"]);
            s.channel_name = str_of(&ch["name"]);
            let self_id = s.self_id.clone();
            if let Some(arr) = ch["voice_states"].as_array() {
                for vs in arr {
                    if let Some(m) = parse_voice_state(vs, self_id.as_deref(), &previous) {
                        s.members.push(m);
                    }
                }
            }
        }
        match &s.channel_name {
            None => log::info!("Discord : pas dans un salon vocal"),
            Some(n) => log::info!("Discord : salon « {n} », {} autre(s) membre(s)", s.members.len()),
        }
        s.channel_id.clone()
    };
    inner.publish();
    if let Some(id) = channel_id {
        for evt in CHANNEL_EVENTS {
            conn.subscribe(evt, json!({ "channel_id": id })).await?;
        }
    }
    Ok(())
}

fn parse_voice_state(vs: &Value, self_id: Option<&str>, known: &[VoiceMember]) -> Option<VoiceMember> {
    let user = &vs["user"];
    let id = str_of(&user["id"])?;
    if Some(id.as_str()) == self_id {
        return None;
    }
    let name = str_of(&vs["nick"])
        .or_else(|| str_of(&user["global_name"]))
        .or_else(|| str_of(&user["username"]))
        .unwrap_or_else(|| id.clone());
    let raw = vs["volume"].as_f64().unwrap_or(100.0);
    log::debug!("Discord : volume brut de {name} = {raw}");
    let st = &vs["voice_state"];
    let self_mute = st["self_mute"].as_bool().unwrap_or(false) || st["mute"].as_bool().unwrap_or(false);
    let speaking = known.iter().find(|m| m.id == id).map_or(false, |m| m.speaking);
    Some(VoiceMember {
        id,
        name,
        volume: raw.round() as i32,
        local_mute: vs["mute"].as_bool().unwrap_or(false),
        self_mute,
        speaking,
    })
}

fn handle_event(conn: &Arc<Conn>, inner: &Arc<Inner>, evt: &str, data: &Value) {
    match evt {
        "VOICE_CHANNEL_SELECT" => {
            let (c, i) = (conn.clone(), inner.clone());
            tokio::spawn(async move {
                if let Err(e) = load_channel(&c, &i).await {
                    log::warn!("Discord : rechargement du salon échoué ({e:#})");
                }
            });
            return;
        }
        "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => {
            let mut s = inner.state.lock();
            let self_id = s.self_id.clone();
            if let Some(m) = parse_voice_state(data, self_id.as_deref(), &s.members) {
                match s.members.iter_mut().find(|x| x.id == m.id) {
                    Some(x) => *x = m,
                    None => s.members.push(m),
                }
            }
        }
        "VOICE_STATE_DELETE" => {
            if let Some(gone) = str_of(&data["user"]["id"]) {
                inner.state.lock().members.retain(|m| m.id != gone);
            }
        }
        "SPEAKING_START" | "SPEAKING_STOP" => {
            let on = evt == "SPEAKING_START";
            if let Some(uid) = str_of(&data["user_id"]) {
                if let Some(m) = inner.state.lock().members.iter_mut().find(|m| m.id == uid) {
                    m.speaking = on;
                }
            }
        }
        "VOICE_SETTINGS_UPDATE" => {
            let mut s = inner.state.lock();
            if let Some(v) = data["mute"].as_bool() {
                s.self_mute = v;
            }
            if let Some(v) = data["deaf"].as_bool() {
                s.self_deaf = v;
            }
        }
        _ => return,
    }
    inner.publish();
}

