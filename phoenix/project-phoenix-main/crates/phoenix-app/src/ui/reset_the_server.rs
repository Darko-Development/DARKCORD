use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
};
use phoenix_api::{
    models::Snowflake,
    rest::{
        guild_manage::{AdminCall, GuildEdit, NewChannelKind, RoleEdit},
        guild_server::ServerCall,
    },
};
use phoenix_backend::{
    backend::Backend,
    types::{
        actions::{ActionReply, ActionRequest},
        home::NavRequest,
    },
};
use serde_json::Value;

use crate::{app::PhoenixApp, model::Id};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpeedPreset {
    Instant,
    Lightning,
    Fast,
    Normal,
    Slow,
    VerySlow,
    UltraSlow,
    Custom,
}

impl SpeedPreset {
    fn label(self) -> &'static str {
        match self {
            Self::Instant => "Instant",
            Self::Lightning => "Lightning",
            Self::Fast => "Fast",
            Self::Normal => "Normal",
            Self::Slow => "Slow",
            Self::VerySlow => "Very Slow",
            Self::UltraSlow => "Ultra",
            Self::Custom => "Custom",
        }
    }

    fn base_ms(self) -> u64 {
        match self {
            Self::Instant => 0,
            Self::Lightning => 50,
            Self::Fast => 100,
            Self::Normal => 500,
            Self::Slow => 1000,
            Self::VerySlow => 2000,
            Self::UltraSlow => 3000,
            Self::Custom => 500,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MemberAction {
    None,
    Kick,
    Ban,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Config,
    Confirm1,
    Confirm2,
    ConfirmRestore,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogKind {
    Ok,
    Err,
    Warn,
    Info,
}

#[derive(Clone)]
struct LogEntry {
    text: SharedString,
    kind: LogKind,
}

#[derive(Clone, Debug)]
struct BackupRole {
    original_id: String,
    name: String,
    permissions: String,
    color: u32,
    position: i64,
    hoist: bool,
    mentionable: bool,
}

#[derive(Clone, Debug)]
struct BackupPermOverwrite {
    channel_name: String,
    target_id: String,
    target_name: String,
    target_type: String,
    allow: String,
    deny: String,
}

#[derive(Clone, Debug)]
struct BackupChannel {
    original_id: String,
    name: String,
    channel_type: u8,
    position: i64,
    category_name: Option<String>,
    topic: Option<String>,
    slowmode_delay: u32,
    nsfw: bool,
}

#[derive(Clone, Debug)]
struct CachedMember {
    id: String,
    username: String,
    bot: bool,
    action: String,
    timestamp_ms: u64,
    role_names: Vec<String>,
}

#[derive(Clone, Debug)]
struct ServerBackup {
    guild_id: String,
    server_name: String,
    timestamp_ms: u64,
    source: String,
    roles: Vec<BackupRole>,
    channels: Vec<BackupChannel>,
    permissions: Vec<BackupPermOverwrite>,
    cached_members: Vec<CachedMember>,
}

struct RtsState {
    guild_id: Option<Id>,
    step: Step,
    final_ack: bool,
    speed: SpeedPreset,
    custom_delay_sec: f64,
    member_action: MemberAction,
    auto_backup: bool,
    auto_leave: bool,
    new_server_name: String,
    create_channels: bool,
    channel_name: String,
    num_channels: u32,
    custom_message: String,
    create_roles: bool,
    role_name: String,
    num_roles: u32,
    backup: Option<ServerBackup>,
    running: bool,
    mode: Option<&'static str>,
    progress: u8,
    logs: Vec<LogEntry>,
    last_invite: Option<String>,
    cancel_flag: Arc<AtomicBool>,
}

impl Default for RtsState {
    fn default() -> Self {
        Self {
            guild_id: None,
            step: Step::Config,
            final_ack: false,
            speed: SpeedPreset::Normal,
            custom_delay_sec: 0.5,
            member_action: MemberAction::None,
            auto_backup: true,
            auto_leave: false,
            new_server_name: String::new(),
            create_channels: false,
            channel_name: "channel".into(),
            num_channels: 50,
            custom_message: String::new(),
            create_roles: false,
            role_name: "role".into(),
            num_roles: 50,
            backup: None,
            running: false,
            mode: None,
            progress: 0,
            logs: Vec::new(),
            last_invite: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }
}

thread_local! {
    static STATE: RefCell<RtsState> = RefCell::new(RtsState::default());
}

fn z(v: f32) -> gpui::Pixels {
    gpui::px(v)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn backup_dir() -> PathBuf {
    let base = phoenix_darkcord::DarkcordConfig::default_path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("reset-the-server")
}

fn backup_path(guild_id: u64) -> PathBuf {
    backup_dir().join(format!("freshstart_backup_{guild_id}.json"))
}

fn load_backup(guild_id: u64) -> Option<ServerBackup> {
    let raw = fs::read_to_string(backup_path(guild_id)).ok()?;
    let v: Value = serde_json::from_str(&raw).ok()?;
    let str_field = |obj: &Value, key: &str| obj.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string();

    let roles = v.get("roles").and_then(|x| x.as_array()).map(|arr| {
        arr.iter().map(|r| BackupRole {
            original_id: str_field(r, "original_id"),
            name: str_field(r, "name"),
            permissions: r.get("permissions").and_then(|x| x.as_str()).unwrap_or("0").to_string(),
            color: r.get("color").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
            position: r.get("position").and_then(|x| x.as_i64()).unwrap_or(0),
            hoist: r.get("hoist").and_then(|x| x.as_bool()).unwrap_or(false),
            mentionable: r.get("mentionable").and_then(|x| x.as_bool()).unwrap_or(false),
        }).collect()
    }).unwrap_or_default();

    let channels = v.get("channels").and_then(|x| x.as_array()).map(|arr| {
        arr.iter().map(|c| BackupChannel {
            original_id: str_field(c, "original_id"),
            name: str_field(c, "name"),
            channel_type: c.get("channel_type").and_then(|x| x.as_u64()).unwrap_or(0) as u8,
            position: c.get("position").and_then(|x| x.as_i64()).unwrap_or(0),
            category_name: c.get("category_name").and_then(|x| x.as_str()).map(|s| s.to_string()),
            topic: c.get("topic").and_then(|x| x.as_str()).map(|s| s.to_string()),
            slowmode_delay: c.get("slowmode_delay").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
            nsfw: c.get("nsfw").and_then(|x| x.as_bool()).unwrap_or(false),
        }).collect()
    }).unwrap_or_default();

    let permissions = v.get("permissions").and_then(|x| x.as_array()).map(|arr| {
        arr.iter().map(|p| BackupPermOverwrite {
            channel_name: str_field(p, "channel_name"),
            target_id: str_field(p, "target_id"),
            target_name: str_field(p, "target_name"),
            target_type: p.get("target_type").and_then(|x| x.as_str()).unwrap_or("role").to_string(),
            allow: p.get("allow").and_then(|x| x.as_str()).unwrap_or("0").to_string(),
            deny: p.get("deny").and_then(|x| x.as_str()).unwrap_or("0").to_string(),
        }).collect()
    }).unwrap_or_default();

    let cached_members = v.get("cached_members").and_then(|x| x.as_array()).map(|arr| {
        arr.iter().map(|m| CachedMember {
            id: str_field(m, "id"),
            username: str_field(m, "username"),
            bot: m.get("bot").and_then(|x| x.as_bool()).unwrap_or(false),
            action: m.get("action").and_then(|x| x.as_str()).unwrap_or("kick").to_string(),
            timestamp_ms: m.get("timestamp_ms").and_then(|x| x.as_u64()).unwrap_or(0),
            role_names: m.get("role_names").and_then(|x| x.as_array())
                .map(|rs| rs.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default(),
        }).collect()
    }).unwrap_or_default();

    Some(ServerBackup {
        guild_id: str_field(&v, "guild_id"),
        server_name: str_field(&v, "server_name"),
        timestamp_ms: v.get("timestamp_ms").and_then(|x| x.as_u64()).unwrap_or(0),
        source: v.get("source").and_then(|x| x.as_str()).unwrap_or("auto").to_string(),
        roles,
        channels,
        permissions,
        cached_members,
    })
}

fn save_backup(backup: &ServerBackup) -> Result<PathBuf, String> {
    let dir = backup_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let gid = backup.guild_id.parse::<u64>().unwrap_or(0);
    let path = backup_path(gid);
    let roles_v: Vec<Value> = backup.roles.iter().map(|r| serde_json::json!({
        "original_id": r.original_id,
        "name": r.name,
        "permissions": r.permissions,
        "color": r.color,
        "position": r.position,
        "hoist": r.hoist,
        "mentionable": r.mentionable,
    })).collect();
    let channels_v: Vec<Value> = backup.channels.iter().map(|c| serde_json::json!({
        "original_id": c.original_id,
        "name": c.name,
        "channel_type": c.channel_type,
        "position": c.position,
        "category_name": c.category_name,
        "topic": c.topic,
        "slowmode_delay": c.slowmode_delay,
        "nsfw": c.nsfw,
    })).collect();
    let perms_v: Vec<Value> = backup.permissions.iter().map(|p| serde_json::json!({
        "channel_name": p.channel_name,
        "target_id": p.target_id,
        "target_name": p.target_name,
        "target_type": p.target_type,
        "allow": p.allow,
        "deny": p.deny,
    })).collect();
    let members_v: Vec<Value> = backup.cached_members.iter().map(|m| serde_json::json!({
        "id": m.id,
        "username": m.username,
        "bot": m.bot,
        "action": m.action,
        "timestamp_ms": m.timestamp_ms,
        "role_names": m.role_names,
    })).collect();
    let doc = serde_json::json!({
        "guild_id": backup.guild_id,
        "server_name": backup.server_name,
        "timestamp_ms": backup.timestamp_ms,
        "source": backup.source,
        "roles": roles_v,
        "channels": channels_v,
        "permissions": perms_v,
        "cached_members": members_v,
    });
    let json = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn set_guild(guild: Id) {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.guild_id = Some(guild);
        st.step = Step::Config;
        st.final_ack = false;
        st.backup = load_backup(guild.0);
    });
}

fn has_admin(app: &PhoenixApp, guild_id: Id) -> bool {
    if let Some(g) = app.guilds.iter().find(|g| g.id == guild_id) {
        if g.owner == Some(app.me.id) {
            return true;
        }
    }
    phoenix_backend::perms::has_perm(
        app.backend.guild_permissions(guild_id),
        phoenix_backend::perms::ADMINISTRATOR,
    )
}

fn push_log(text: impl Into<String>, kind: LogKind) {
    let text = text.into();
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.logs.len() >= 250 {
            st.logs.remove(0);
        }
        st.logs.push(LogEntry { text: SharedString::from(text), kind });
    });
}

fn set_progress(p: u8) {
    STATE.with(|s| s.borrow_mut().progress = p.min(100));
}

fn effective_delay_ms(speed: SpeedPreset, custom_sec: f64) -> u64 {
    if speed == SpeedPreset::Custom {
        (custom_sec.max(0.3) * 1000.0).round() as u64
    } else {
        speed.base_ms()
    }
}

fn hsv_to_rgb_u32(h_deg: f64, s: f64, v: f64) -> u32 {
    let h = ((h_deg % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let ri = ((r + m) * 255.0).round() as u32;
    let gi = ((g + m) * 255.0).round() as u32;
    let bi = ((b + m) * 255.0).round() as u32;
    (ri << 16) | (gi << 8) | bi
}

async fn sleep_ms(ms: u64, cx: &gpui::AsyncApp) {
    if ms > 0 {
        cx.background_executor().timer(Duration::from_millis(ms)).await;
    }
}

async fn admin_call(
    backend: &Arc<dyn Backend>,
    call: AdminCall,
    cancel: &AtomicBool,
    cx: &gpui::AsyncApp,
) -> Result<Value, String> {
    for attempt in 0..4 {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled by user".into());
        }
        match backend.action(ActionRequest::Admin(call.clone())).await {
            Ok(ActionReply::Json(v)) => return Ok(v),
            Ok(_) => return Ok(Value::Null),
            Err(e) => {
                let msg = e.0;
                let lower = msg.to_ascii_lowercase();
                if (lower.contains("429") || lower.contains("rate limit") || lower.contains("too many")) && attempt < 3 {
                    push_log("Rate limited (429) — waiting 2.5s...", LogKind::Warn);
                    cx.background_executor().timer(Duration::from_millis(2_500)).await;
                    continue;
                }
                return Err(msg);
            }
        }
    }
    Err("Rate limit retries exhausted".into())
}

async fn create_backup(
    backend: &Arc<dyn Backend>,
    guild_id: Id,
    source: &str,
    preserve_members: Vec<CachedMember>,
    cancel: &AtomicBool,
    cx: &gpui::AsyncApp,
) -> Result<ServerBackup, String> {
    let gsf = Snowflake(guild_id.0);
    push_log(format!("Saving {source} backup..."), LogKind::Info);
    let guild_val = admin_call(backend, AdminCall::Guild { guild: gsf }, cancel, cx).await?;
    let roles_val = admin_call(backend, AdminCall::Roles { guild: gsf }, cancel, cx).await?;
    let ch_val = admin_call(backend, AdminCall::Server(ServerCall::Channels { guild: gsf }), cancel, cx).await?;

    let mut role_name_by_id: HashMap<String, String> = HashMap::new();
    let mut roles = Vec::new();
    if let Some(arr) = roles_val.as_array() {
        for r in arr {
            let rid = r.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let rname = r.get("name").and_then(|v| v.as_str()).unwrap_or("role").to_string();
            role_name_by_id.insert(rid.clone(), rname.clone());
            let managed = r.get("managed").and_then(|v| v.as_bool()).unwrap_or(false);
            if rid == guild_id.0.to_string() || managed || rname == "@everyone" {
                continue;
            }
            roles.push(BackupRole {
                original_id: rid,
                name: rname,
                permissions: r.get("permissions").and_then(|v| v.as_str()).unwrap_or("0").to_string(),
                color: r.get("color").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                position: r.get("position").and_then(|v| v.as_i64()).unwrap_or(0),
                hoist: r.get("hoist").and_then(|v| v.as_bool()).unwrap_or(false),
                mentionable: r.get("mentionable").and_then(|v| v.as_bool()).unwrap_or(false),
            });
        }
    }
    roles.sort_by_key(|r| r.position);

    let mut cat_name_by_id: HashMap<String, String> = HashMap::new();
    let mut channels = Vec::new();
    let mut permissions = Vec::new();
    if let Some(arr) = ch_val.as_array() {
        for c in arr {
            if c.get("type").and_then(|v| v.as_u64()).unwrap_or(0) == 4 {
                if let (Some(id), Some(name)) = (c.get("id").and_then(|v| v.as_str()), c.get("name").and_then(|v| v.as_str())) {
                    cat_name_by_id.insert(id.to_string(), name.to_string());
                }
            }
        }
        let mut sorted: Vec<&Value> = arr.iter().collect();
        sorted.sort_by_key(|c| {
            let t = c.get("type").and_then(|v| v.as_u64()).unwrap_or(0);
            let p = c.get("position").and_then(|v| v.as_i64()).unwrap_or(0);
            (if t == 4 { 0 } else { 1 }, p)
        });
        for c in sorted {
            let cid = c.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or("channel").to_string();
            let ctype = c.get("type").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
            let parent = c.get("parent_id").and_then(|v| v.as_str()).and_then(|pid| cat_name_by_id.get(pid).cloned());
            channels.push(BackupChannel {
                original_id: cid,
                name: cname.clone(),
                channel_type: ctype,
                position: c.get("position").and_then(|v| v.as_i64()).unwrap_or(0),
                category_name: parent,
                topic: c.get("topic").and_then(|v| v.as_str()).map(|s| s.to_string()),
                slowmode_delay: c.get("rate_limit_per_user").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                nsfw: c.get("nsfw").and_then(|v| v.as_bool()).unwrap_or(false),
            });
            if let Some(ows) = c.get("permission_overwrites").and_then(|v| v.as_array()) {
                for ow in ows {
                    let tid = ow.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let is_role = ow.get("type").and_then(|v| v.as_u64()).unwrap_or(0) == 0;
                    let tname = if is_role {
                        role_name_by_id.get(&tid).cloned().unwrap_or_else(|| tid.clone())
                    } else {
                        tid.clone()
                    };
                    permissions.push(BackupPermOverwrite {
                        channel_name: cname.clone(),
                        target_id: tid,
                        target_name: tname,
                        target_type: if is_role { "role".into() } else { "member".into() },
                        allow: ow.get("allow").and_then(|v| v.as_str()).unwrap_or("0").to_string(),
                        deny: ow.get("deny").and_then(|v| v.as_str()).unwrap_or("0").to_string(),
                    });
                }
            }
        }
    }

    let backup = ServerBackup {
        guild_id: guild_id.0.to_string(),
        server_name: guild_val.get("name").and_then(|v| v.as_str()).unwrap_or("Server").to_string(),
        timestamp_ms: now_ms(),
        source: source.to_string(),
        roles,
        channels,
        permissions,
        cached_members: preserve_members,
    };
    let path = save_backup(&backup)?;
    push_log(
        format!(
            "Backup saved ({} roles, {} channels/categories, {} perms) -> {}",
            backup.roles.len(),
            backup.channels.len(),
            backup.permissions.len(),
            path.file_name().and_then(|s| s.to_str()).unwrap_or("backup.json")
        ),
        LogKind::Ok,
    );
    Ok(backup)
}

async fn delete_all_roles(
    backend: &Arc<dyn Backend>,
    guild_id: Id,
    delay_ms: u64,
    cancel: &AtomicBool,
    cx: &gpui::AsyncApp,
) -> (usize, usize) {
    let gsf = Snowflake(guild_id.0);
    let mut deleted = 0usize;
    let mut failed = 0usize;
    let mut blocked = HashSet::new();

    for pass in 1..=4 {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(Value::Array(roles)) = admin_call(backend, AdminCall::Roles { guild: gsf }, cancel, cx).await else {
            break;
        };
        let mut cands: Vec<(i64, u64, String)> = roles
            .iter()
            .filter_map(|r| {
                let id_s = r.get("id")?.as_str()?;
                let id_u = id_s.parse::<u64>().ok()?;
                let managed = r.get("managed").and_then(|v| v.as_bool()).unwrap_or(false);
                let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("role").to_string();
                if id_u == guild_id.0 || managed || name == "@everyone" || blocked.contains(&id_u) {
                    return None;
                }
                let pos = r.get("position").and_then(|v| v.as_i64()).unwrap_or(0);
                Some((pos, id_u, name))
            })
            .collect();
        if cands.is_empty() {
            break;
        }
        cands.sort_by_key(|(pos, _, _)| std::cmp::Reverse(*pos));
        push_log(format!("Role delete pass {pass}/4: {} role(s)...", cands.len()), LogKind::Info);
        let mut pass_progress = 0usize;
        for (_, rid, rname) in cands {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            match admin_call(backend, AdminCall::DeleteRole { guild: gsf, role: Snowflake(rid) }, cancel, cx).await {
                Ok(_) => {
                    deleted += 1;
                    pass_progress += 1;
                    sleep_ms(delay_ms, cx).await;
                }
                Err(e) => {
                    failed += 1;
                    blocked.insert(rid);
                    push_log(format!("Skipped role @{rname}: {e}"), LogKind::Warn);
                }
            }
        }
        if pass_progress == 0 {
            break;
        }
        sleep_ms(400, cx).await;
    }
    (deleted, failed)
}

fn start_manual_backup(app: &mut PhoenixApp, cx: &mut Context<PhoenixApp>) {
    let Some(gid) = STATE.with(|s| s.borrow().guild_id) else { return };
    let preserve = STATE.with(|s| s.borrow().backup.as_ref().map(|b| b.cached_members.clone()).unwrap_or_default());
    let backend = app.backend.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    cx.spawn(async move |this, cx| {
        match create_backup(&backend, gid, "manual", preserve, &cancel, cx).await {
            Ok(b) => {
                STATE.with(|s| s.borrow_mut().backup = Some(b));
                let _ = this.update(cx, |a, cx| {
                    a.parity_toast("Backup snapshot saved!", cx);
                    cx.notify();
                });
            }
            Err(e) => {
                push_log(format!("Backup failed: {e}"), LogKind::Err);
                let _ = this.update(cx, |a, cx| {
                    a.parity_toast(format!("Backup failed: {e}"), cx);
                    cx.notify();
                });
            }
        }
    })
    .detach();
}

fn start_freshstart(app: &mut PhoenixApp, cx: &mut Context<PhoenixApp>) {
    let snap = STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.running {
            return None;
        }
        let gid = st.guild_id?;
        st.running = true;
        st.mode = Some("reset");
        st.progress = 0;
        st.logs.clear();
        st.last_invite = None;
        st.cancel_flag = Arc::new(AtomicBool::new(false));
        let delay_ms = effective_delay_ms(st.speed, st.custom_delay_sec);
        let eff_name = if !st.new_server_name.trim().is_empty() {
            st.new_server_name.trim().to_string()
        } else if st.create_channels && st.create_roles {
            let cn = st.channel_name.trim();
            if cn.is_empty() { "channel".to_string() } else { cn.to_string() }
        } else {
            String::new()
        };
        Some((
            gid,
            delay_ms,
            st.member_action,
            st.auto_backup,
            st.auto_leave,
            eff_name,
            st.create_channels,
            st.channel_name.trim().to_string(),
            st.num_channels.clamp(1, 100),
            st.custom_message.trim().to_string(),
            st.create_roles,
            st.role_name.trim().to_string(),
            st.num_roles.clamp(1, 100),
            st.backup.clone(),
            st.cancel_flag.clone(),
        ))
    });
    let Some((
        gid, delay_ms, member_action, auto_backup, auto_leave, eff_name,
        create_channels, ch_name_raw, num_channels, custom_msg,
        create_roles, role_name_raw, num_roles, existing_backup, cancel,
    )) = snap
    else {
        cx.notify();
        return;
    };

    let ch_name = if ch_name_raw.is_empty() { "channel".to_string() } else { ch_name_raw };
    let role_name = if role_name_raw.is_empty() { "role".to_string() } else { role_name_raw };
    let me_id = app.me.id;
    let owner_id = app.guilds.iter().find(|g| g.id == gid).and_then(|g| g.owner);
    let cached_members_list: Vec<(u64, String, bool, Vec<String>)> = app
        .members
        .get(&gid)
        .map(|ms| {
            ms.iter()
                .filter_map(|m| {
                    let u = app.users.get(&m.user)?;
                    let rnames = m.roles.iter().map(|rid| rid.0.to_string()).collect();
                    Some((u.id.0, u.name.to_string(), u.bot, rnames))
                })
                .collect()
        })
        .unwrap_or_default();

    let backend = app.backend.clone();
    cx.spawn(async move |this, cx| {
        let gsf = Snowflake(gid.0);
        let me_sf = Snowflake(me_id.0);
        let mut active_backup = existing_backup;

        let refresh = |this: &gpui::WeakEntity<PhoenixApp>, cx: &mut gpui::AsyncApp| {
            let _ = this.update(cx, |_, cx| cx.notify());
        };

        // 1. AUTO-BACKUP
        if auto_backup && !cancel.load(Ordering::Relaxed) {
            match create_backup(&backend, gid, "auto", Vec::new(), &cancel, cx).await {
                Ok(b) => {
                    active_backup = Some(b.clone());
                    STATE.with(|s| s.borrow_mut().backup = Some(b));
                }
                Err(e) => push_log(format!("Auto-backup warning: {e}"), LogKind::Warn),
            }
            set_progress(12);
            refresh(&this, cx);
        }

        // 2. KICK / BAN MEMBERS + CACHE IDs
        if member_action != MemberAction::None && !cancel.load(Ordering::Relaxed) {
            let act_str = if member_action == MemberAction::Ban { "ban" } else { "kick" };
            push_log(format!("Collecting members to {act_str} (bots first, then humans)..."), LogKind::Info);
            let mut targets: Vec<(u64, String, bool, Vec<String>)> = cached_members_list.clone();
            if targets.is_empty() {
                if let Ok(Value::Array(arr)) = admin_call(
                    &backend,
                    AdminCall::SearchMembers { guild: gsf, query: String::new(), limit: 1000 },
                    &cancel,
                    cx,
                )
                .await
                {
                    for m in arr {
                        if let Some(u) = m.get("user") {
                            if let Some(uid) = u.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                                let uname = u.get("username").and_then(|v| v.as_str()).unwrap_or("user").to_string();
                                let bot = u.get("bot").and_then(|v| v.as_bool()).unwrap_or(false);
                                targets.push((uid, uname, bot, Vec::new()));
                            }
                        }
                    }
                }
            }
            targets.retain(|(uid, _, _, _)| *uid != me_id.0 && Some(Id(*uid)) != owner_id);
            targets.sort_by_key(|(_, _, bot, _)| if *bot { 0u8 } else { 1u8 });

            let mut cached = active_backup.as_ref().map(|b| b.cached_members.clone()).unwrap_or_default();
            let mut seen: HashSet<String> = cached.iter().map(|m| m.id.clone()).collect();
            let mut ok_count = 0usize;
            for (uid, uname, bot, role_names) in targets {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let call = if member_action == MemberAction::Ban {
                    AdminCall::Ban { guild: gsf, user: Snowflake(uid), delete_message_seconds: 0 }
                } else {
                    AdminCall::Kick { guild: gsf, user: Snowflake(uid) }
                };
                match admin_call(&backend, call, &cancel, cx).await {
                    Ok(_) => {
                        ok_count += 1;
                        let id_str = uid.to_string();
                        if seen.insert(id_str.clone()) {
                            cached.push(CachedMember {
                                id: id_str,
                                username: uname,
                                bot,
                                action: act_str.to_string(),
                                timestamp_ms: now_ms(),
                                role_names,
                            });
                            if let Some(ref mut b) = active_backup {
                                b.cached_members = cached.clone();
                                if cached.len() == 1 || cached.len() % 10 == 0 {
                                    let _ = save_backup(b);
                                    STATE.with(|s| s.borrow_mut().backup = Some(b.clone()));
                                }
                            }
                        }
                        sleep_ms(delay_ms, cx).await;
                    }
                    Err(e) => push_log(format!("Could not {act_str} {uname}: {e}"), LogKind::Warn),
                }
            }
            if let Some(ref mut b) = active_backup {
                b.cached_members = cached.clone();
                let _ = save_backup(b);
                STATE.with(|s| s.borrow_mut().backup = Some(b.clone()));
            }
            push_log(format!("Member {act_str} complete: {ok_count} removed, {} cached IDs saved.", cached.len()), LogKind::Ok);
            set_progress(32);
            refresh(&this, cx);
        }

        // 3. DELETE NON-CATEGORY CHANNELS
        let mut cat_ids: Vec<(u64, String)> = Vec::new();
        if !cancel.load(Ordering::Relaxed) {
            push_log("Deleting non-category channels...", LogKind::Info);
            if let Ok(Value::Array(ch_arr)) = admin_call(&backend, AdminCall::Server(ServerCall::Channels { guild: gsf }), &cancel, cx).await {
                let mut del_ch = 0usize;
                for c in &ch_arr {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let cid = c.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok());
                    let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or("channel").to_string();
                    let ctype = c.get("type").and_then(|v| v.as_u64()).unwrap_or(0);
                    let Some(cid) = cid else { continue };
                    if ctype == 4 {
                        cat_ids.push((cid, cname));
                        continue;
                    }
                    if admin_call(&backend, AdminCall::DeleteChannel { channel: Snowflake(cid) }, &cancel, cx).await.is_ok() {
                        del_ch += 1;
                        sleep_ms(delay_ms, cx).await;
                    }
                }
                push_log(format!("Deleted {del_ch} channel(s)."), LogKind::Ok);
            }
            set_progress(50);
            refresh(&this, cx);
        }

        // 4. DELETE ALL DELETABLE ROLES
        if !cancel.load(Ordering::Relaxed) {
            let (del_r, fail_r) = delete_all_roles(&backend, gid, delay_ms, &cancel, cx).await;
            push_log(format!("Deleted {del_r} role(s) ({fail_r} skipped/blocked)."), LogKind::Ok);
            set_progress(66);
            refresh(&this, cx);
        }

        // 5. DELETE ALL CATEGORIES
        if !cancel.load(Ordering::Relaxed) {
            let mut del_cat = 0usize;
            for (cid, _) in cat_ids {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                if admin_call(&backend, AdminCall::DeleteChannel { channel: Snowflake(cid) }, &cancel, cx).await.is_ok() {
                    del_cat += 1;
                    sleep_ms(delay_ms, cx).await;
                }
            }
            push_log(format!("Deleted {del_cat} category/categories."), LogKind::Ok);
            set_progress(75);
            refresh(&this, cx);
        }

        // 6. RENAME SERVER
        if !eff_name.is_empty() && !cancel.load(Ordering::Relaxed) {
            match admin_call(
                &backend,
                AdminCall::EditGuild { guild: gsf, edit: GuildEdit { name: Some(eff_name.clone()), ..Default::default() } },
                &cancel,
                cx,
            )
            .await
            {
                Ok(_) => push_log(format!("Renamed server to \"{eff_name}\"."), LogKind::Ok),
                Err(e) => push_log(format!("Rename failed: {e}"), LogKind::Warn),
            }
        }

        // 7. CREATE CATEGORIES + CHANNELS (+ BROADCAST)
        let mut created_ch_ids: Vec<u64> = Vec::new();
        if create_channels && !cancel.load(Ordering::Relaxed) {
            push_log(format!("Creating {num_channels} category + channel pair(s) named \"{ch_name}\"..."), LogKind::Info);
            for i in 0..num_channels {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let cat_res = admin_call(
                    &backend,
                    AdminCall::CreateChannel {
                        guild: gsf,
                        name: format!("{ch_name}-category-{}", i + 1),
                        kind: NewChannelKind::Category,
                        parent: None,
                        private: false,
                        me: me_sf,
                        members: Vec::new(),
                    },
                    &cancel,
                    cx,
                )
                .await;
                let parent_sf = cat_res
                    .ok()
                    .and_then(|v| v.get("id").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok()))
                    .map(Snowflake);
                sleep_ms(delay_ms / 2, cx).await;
                if let Ok(ch_val) = admin_call(
                    &backend,
                    AdminCall::CreateChannel {
                        guild: gsf,
                        name: ch_name.clone(),
                        kind: NewChannelKind::Text,
                        parent: parent_sf,
                        private: false,
                        me: me_sf,
                        members: Vec::new(),
                    },
                    &cancel,
                    cx,
                )
                .await
                {
                    if let Some(cid) = ch_val.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                        created_ch_ids.push(cid);
                    }
                }
                sleep_ms(delay_ms, cx).await;
            }
            push_log(format!("Created {} channel(s).", created_ch_ids.len()), LogKind::Ok);
            if !custom_msg.is_empty() && !created_ch_ids.is_empty() && !cancel.load(Ordering::Relaxed) {
                let text = format!("@everyone {custom_msg}");
                let mut sent = 0usize;
                for cid in &created_ch_ids {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    if backend.send_message(Id(*cid), text.clone(), None).await.is_ok() {
                        sent += 1;
                        sleep_ms(delay_ms / 2, cx).await;
                    }
                }
                push_log(format!("Broadcasted custom message to {sent} channel(s)."), LogKind::Ok);
            }
            set_progress(88);
            refresh(&this, cx);
        }

        // 8. CREATE RAINBOW ROLES (exact HSV spectrum match)
        if create_roles && !cancel.load(Ordering::Relaxed) {
            push_log(format!("Creating {num_roles} rainbow role(s) named \"{role_name}\"..."), LogKind::Info);
            let mut created_r = 0usize;
            for i in 0..num_roles {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let hue = (i as f64 * 360.0) / num_roles as f64;
                let col = hsv_to_rgb_u32(hue, 0.8, 0.9);
                if admin_call(
                    &backend,
                    AdminCall::CreateRole {
                        guild: gsf,
                        edit: RoleEdit { name: Some(role_name.clone()), color: Some(col), ..Default::default() },
                    },
                    &cancel,
                    cx,
                )
                .await
                .is_ok()
                {
                    created_r += 1;
                    sleep_ms(delay_ms, cx).await;
                }
            }
            push_log(format!("Created {created_r}/{num_roles} rainbow role(s)."), LogKind::Ok);
            set_progress(95);
            refresh(&this, cx);
        }

        // 9. AUTO-LEAVE
        if auto_leave && !cancel.load(Ordering::Relaxed) {
            push_log("Leaving server in 3 seconds...", LogKind::Warn);
            sleep_ms(3_000, cx).await;
            if !cancel.load(Ordering::Relaxed) {
                let _ = this.update(cx, |a, cx| {
                    a.nav_request(NavRequest::LeaveGuild { guild: gid, lurking: false }, cx, |_, _, _| {});
                });
            }
        }

        let cancelled = cancel.load(Ordering::Relaxed);
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.running = false;
            st.mode = None;
            if !cancelled {
                st.progress = 100;
            }
        });
        if cancelled {
            push_log("Reset stopped by user. Any saved backup & cached member IDs were kept.", LogKind::Warn);
        } else {
            push_log("Reset / Freshstart COMPLETE! Click Restore Server anytime to bring everything back.", LogKind::Ok);
        }
        let _ = this.update(cx, |a, cx| {
            a.parity_toast(
                if cancelled { "Reset stopped." } else { "Reset the Server completed!" },
                cx,
            );
            cx.notify();
        });
    })
    .detach();
}

fn start_restore(app: &mut PhoenixApp, cx: &mut Context<PhoenixApp>) {
    let snap = STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.running {
            return None;
        }
        let gid = st.guild_id?;
        let backup = st.backup.clone()?;
        st.running = true;
        st.mode = Some("restore");
        st.progress = 0;
        st.logs.clear();
        st.last_invite = None;
        st.cancel_flag = Arc::new(AtomicBool::new(false));
        Some((gid, backup, st.cancel_flag.clone()))
    });
    let Some((gid, backup, cancel)) = snap else {
        cx.notify();
        return;
    };
    let me_sf = Snowflake(app.me.id.0);
    let backend = app.backend.clone();

    cx.spawn(async move |this, cx| {
        let gsf = Snowflake(gid.0);
        let refresh = |this: &gpui::WeakEntity<PhoenixApp>, cx: &mut gpui::AsyncApp| {
            let _ = this.update(cx, |_, cx| cx.notify());
        };

        push_log(format!("Restoring \"{}\" from backup...", backup.server_name), LogKind::Info);
        // 1. Delete current channels
        if let Ok(Value::Array(cur_ch)) = admin_call(&backend, AdminCall::Server(ServerCall::Channels { guild: gsf }), &cancel, cx).await {
            for c in cur_ch {
                if cancel.load(Ordering::Relaxed) { break; }
                if let Some(cid) = c.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                    let _ = admin_call(&backend, AdminCall::DeleteChannel { channel: Snowflake(cid) }, &cancel, cx).await;
                    sleep_ms(250, cx).await;
                }
            }
        }
        set_progress(18);
        refresh(&this, cx);

        // 2. Delete current deletable roles
        let _ = delete_all_roles(&backend, gid, 250, &cancel, cx).await;
        set_progress(32);
        refresh(&this, cx);

        // 3. Restore server name
        if !backup.server_name.is_empty() && !cancel.load(Ordering::Relaxed) {
            let _ = admin_call(
                &backend,
                AdminCall::EditGuild { guild: gsf, edit: GuildEdit { name: Some(backup.server_name.clone()), ..Default::default() } },
                &cancel,
                cx,
            )
            .await;
            push_log(format!("Restored server name \"{}\".", backup.server_name), LogKind::Ok);
        }

        // 4. Recreate roles
        let mut role_by_orig: HashMap<String, u64> = HashMap::new();
        let mut role_by_name: HashMap<String, u64> = HashMap::new();
        role_by_orig.insert(gid.0.to_string(), gid.0);
        role_by_name.insert("@everyone".into(), gid.0);

        for r in &backup.roles {
            if cancel.load(Ordering::Relaxed) { break; }
            let perms = r.permissions.parse::<u64>().ok();
            let edit = RoleEdit {
                name: Some(r.name.clone()),
                color: Some(r.color),
                hoist: Some(r.hoist),
                mentionable: Some(r.mentionable),
                permissions: perms,
                ..Default::default()
            };
            if let Ok(nr) = admin_call(&backend, AdminCall::CreateRole { guild: gsf, edit }, &cancel, cx).await {
                if let Some(nid) = nr.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                    role_by_orig.insert(r.original_id.clone(), nid);
                    role_by_name.insert(r.name.clone(), nid);
                }
                sleep_ms(250, cx).await;
            }
        }
        set_progress(58);
        refresh(&this, cx);

        // 5. Recreate categories & channels + permission overwrites
        let mut cat_by_name: HashMap<String, Snowflake> = HashMap::new();
        for c in backup.channels.iter().filter(|c| c.channel_type == 4) {
            if cancel.load(Ordering::Relaxed) { break; }
            if let Ok(nc) = admin_call(
                &backend,
                AdminCall::CreateChannel {
                    guild: gsf,
                    name: c.name.clone(),
                    kind: NewChannelKind::Category,
                    parent: None,
                    private: false,
                    me: me_sf,
                    members: Vec::new(),
                },
                &cancel,
                cx,
            )
            .await
            {
                if let Some(nid) = nc.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                    cat_by_name.insert(c.name.clone(), Snowflake(nid));
                }
                sleep_ms(250, cx).await;
            }
        }

        let mut first_text_ch: Option<u64> = None;
        for c in backup.channels.iter().filter(|c| c.channel_type != 4) {
            if cancel.load(Ordering::Relaxed) { break; }
            let kind = match c.channel_type {
                2 => NewChannelKind::Voice,
                5 => NewChannelKind::Announcement,
                13 => NewChannelKind::Stage,
                15 => NewChannelKind::Forum,
                _ => NewChannelKind::Text,
            };
            let parent = c.category_name.as_ref().and_then(|n| cat_by_name.get(n).copied());
            if let Ok(nc) = admin_call(
                &backend,
                AdminCall::CreateChannel {
                    guild: gsf,
                    name: c.name.clone(),
                    kind,
                    parent,
                    private: false,
                    me: me_sf,
                    members: Vec::new(),
                },
                &cancel,
                cx,
            )
            .await
            {
                if let Some(nid) = nc.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                    if first_text_ch.is_none() && matches!(kind, NewChannelKind::Text | NewChannelKind::Announcement) {
                        first_text_ch = Some(nid);
                    }
                    // Apply saved topic/slowmode/nsfw
                    if c.topic.is_some() || c.slowmode_delay > 0 || c.nsfw {
                        let _ = admin_call(
                            &backend,
                            AdminCall::PatchChannel {
                                channel: Snowflake(nid),
                                body: serde_json::json!({
                                    "topic": c.topic,
                                    "rate_limit_per_user": c.slowmode_delay,
                                    "nsfw": c.nsfw,
                                }),
                            },
                            &cancel,
                            cx,
                        )
                        .await;
                    }
                    // Apply saved permission overwrites
                    for ow in backup.permissions.iter().filter(|p| p.channel_name == c.name) {
                        let target_id = if ow.target_type == "role" {
                            role_by_orig.get(&ow.target_id).or_else(|| role_by_name.get(&ow.target_name)).copied()
                        } else {
                            ow.target_id.parse::<u64>().ok()
                        };
                        if let Some(tid) = target_id {
                            let allow = ow.allow.parse::<u64>().unwrap_or(0);
                            let deny = ow.deny.parse::<u64>().unwrap_or(0);
                            let _ = admin_call(
                                &backend,
                                AdminCall::SetOverwrite {
                                    channel: Snowflake(nid),
                                    target: Snowflake(tid),
                                    kind: if ow.target_type == "role" { 0 } else { 1 },
                                    allow,
                                    deny,
                                },
                                &cancel,
                                cx,
                            )
                            .await;
                        }
                    }
                }
                sleep_ms(250, cx).await;
            }
        }
        set_progress(76);
        refresh(&this, cx);

        // 6. UNBAN ALL CACHED BANNED MEMBERS
        let banned: Vec<&CachedMember> = backup.cached_members.iter().filter(|m| m.action == "ban").collect();
        if !banned.is_empty() && !cancel.load(Ordering::Relaxed) {
            push_log(format!("Unbanning {} cached banned member(s)...", banned.len()), LogKind::Info);
            let mut unbanned = 0usize;
            for m in banned {
                if cancel.load(Ordering::Relaxed) { break; }
                if let Ok(uid) = m.id.parse::<u64>() {
                    if admin_call(&backend, AdminCall::Unban { guild: gsf, user: Snowflake(uid) }, &cancel, cx).await.is_ok() {
                        unbanned += 1;
                    }
                    sleep_ms(300, cx).await;
                }
            }
            push_log(format!("Unbanned {unbanned} cached member(s)."), LogKind::Ok);
        }
        set_progress(86);

        // 7. CREATE NEW INVITE & DM CACHED MEMBERS
        if first_text_ch.is_none() && !cancel.load(Ordering::Relaxed) {
            if let Ok(nc) = admin_call(
                &backend,
                AdminCall::CreateChannel {
                    guild: gsf,
                    name: "general".into(),
                    kind: NewChannelKind::Text,
                    parent: None,
                    private: false,
                    me: me_sf,
                    members: Vec::new(),
                },
                &cancel,
                cx,
            )
            .await
            {
                first_text_ch = nc.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok());
            }
        }

        if let Some(cid) = first_text_ch {
            if !cancel.load(Ordering::Relaxed) {
                let mut invite_url: Option<String> = None;
                match admin_call(
                    &backend,
                    AdminCall::CreateInvite {
                        channel: Snowflake(cid),
                        max_age: 0,
                        max_uses: 0,
                        temporary: false,
                        unique: true,
                    },
                    &cancel,
                    cx,
                )
                .await
                {
                    Ok(inv) => {
                        if let Some(code) = inv.get("code").and_then(|v| v.as_str()) {
                            let url = format!("https://discord.gg/{code}");
                            invite_url = Some(url.clone());
                            STATE.with(|s| s.borrow_mut().last_invite = Some(url.clone()));
                            push_log(format!("Created restore invite: {url}"), LogKind::Ok);
                        }
                    }
                    Err(e) => push_log(format!("Could not create invite: {e}"), LogKind::Warn),
                }

                let dm_targets: Vec<&CachedMember> = backup.cached_members.iter().filter(|m| !m.bot).collect();
                if let Some(url) = invite_url {
                    if !dm_targets.is_empty() && !cancel.load(Ordering::Relaxed) {
                        push_log(format!("Sending invite DMs to {} cached member(s)...", dm_targets.len()), LogKind::Info);
                        let mut sent = 0usize;
                        let mut failed = 0usize;
                        for m in dm_targets {
                            if cancel.load(Ordering::Relaxed) { break; }
                            if let Ok(uid) = m.id.parse::<u64>() {
                                match backend.open_dm(Id(uid)).await {
                                    Ok(dm_ch) => {
                                        let body = format!(
                                            "**{}** has been restored! You've been unbanned (if previously banned) and here is your new invite back:\n{}",
                                            backup.server_name, url
                                        );
                                        if backend.send_message(dm_ch, body, None).await.is_ok() {
                                            sent += 1;
                                        } else {
                                            failed += 1;
                                        }
                                    }
                                    Err(_) => failed += 1,
                                }
                                sleep_ms(900, cx).await;
                            }
                        }
                        push_log(format!("Invite DMs: {sent} sent, {failed} failed (closed DMs / non-friends)."), if sent > 0 { LogKind::Ok } else { LogKind::Warn });
                    }
                }
            }
        }

        let cancelled = cancel.load(Ordering::Relaxed);
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.running = false;
            st.mode = None;
            if !cancelled {
                st.progress = 100;
            }
        });
        push_log(
            if cancelled { "Restore stopped by user." } else { "Restore COMPLETE!" },
            if cancelled { LogKind::Warn } else { LogKind::Ok },
        );
        let _ = this.update(cx, |a, cx| {
            a.parity_toast(if cancelled { "Restore stopped." } else { "Server restored from backup!" }, cx);
            cx.notify();
        });
    })
    .detach();
}

pub fn render(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let ee_close = cx.entity();
    let ee_snap = cx.entity();
    let ee_start = cx.entity();
    let ee_restore = cx.entity();
    let ee_stop = cx.entity();
    let ee_edit = cx.entity();
    let ee_copy = cx.entity();

    let (
        gid_opt, step, final_ack, speed, custom_delay_sec, member_action,
        auto_backup, auto_leave, new_server_name, create_channels, channel_name,
        num_channels, custom_message, create_roles, role_name, num_roles,
        backup, running, mode, progress, logs, last_invite,
    ) = STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.guild_id.is_none() {
            st.guild_id = app.sel.guild.or_else(|| app.guilds.first().map(|g| g.id));
            if let Some(id) = st.guild_id {
                st.backup = load_backup(id.0);
            }
        }
        (
            st.guild_id, st.step, st.final_ack, st.speed, st.custom_delay_sec, st.member_action,
            st.auto_backup, st.auto_leave, st.new_server_name.clone(), st.create_channels,
            st.channel_name.clone(), st.num_channels, st.custom_message.clone(),
            st.create_roles, st.role_name.clone(), st.num_roles, st.backup.clone(),
            st.running, st.mode, st.progress, st.logs.clone(), st.last_invite.clone(),
        )
    });

    let guild_name = gid_opt
        .and_then(|id| app.guilds.iter().find(|g| g.id == id))
        .map(|g| g.name.to_string())
        .unwrap_or_else(|| "Unknown Server".into());
    let is_admin = gid_opt.map(|id| has_admin(app, id)).unwrap_or(false);
    let delay_ms = effective_delay_ms(speed, custom_delay_sec);
    let delay_label = format!("{:.2}s", delay_ms as f64 / 1000.0);

    let cached_banned = backup.as_ref().map(|b| b.cached_members.iter().filter(|m| m.action == "ban").count()).unwrap_or(0);
    let cached_kicked = backup.as_ref().map(|b| b.cached_members.iter().filter(|m| m.action == "kick").count()).unwrap_or(0);
    let has_backup = backup.is_some();

    let badge_text = if running {
        if mode == Some("restore") { "RESTORING" } else { "RESETTING" }
    } else if has_backup {
        "BACKUP READY"
    } else {
        "ADMIN / OWNER"
    };
    let badge_bg = if running {
        if mode == Some("restore") { gpui::rgba(0x5865f233) } else { gpui::rgba(0xed424533) }
    } else if has_backup {
        gpui::rgba(0x3ba55d2e)
    } else {
        gpui::rgba(0x5865f233)
    };
    let badge_fg = if running {
        if mode == Some("restore") { gpui::rgb(0xaab5ff) } else { gpui::rgb(0xff8083) }
    } else if has_backup {
        gpui::rgb(0x72e89d)
    } else {
        gpui::rgb(0xaab5ff)
    };

    let speed_presets = [
        SpeedPreset::Instant, SpeedPreset::Lightning, SpeedPreset::Fast, SpeedPreset::Normal,
        SpeedPreset::Slow, SpeedPreset::VerySlow, SpeedPreset::UltraSlow, SpeedPreset::Custom,
    ];

    let pill_stat = |text: String, bg: gpui::Rgba, fg: gpui::Rgba| {
        div()
            .px(z(7.))
            .py(z(2.))
            .rounded(z(999.))
            .bg(bg)
            .text_size(z(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(fg)
            .child(text)
    };

    let mut card = div()
        .id("rts-shell")
        .w(z(540.))
        .rounded(z(14.))
        .bg(gpui::rgb(0x0d0f14))
        .border_1()
        .border_color(gpui::rgba(0xffffff18))
        .shadow_lg()
        .overflow_hidden()
        .flex()
        .flex_col();

    // Header
    card = card.child(
        div()
            .px(z(16.))
            .py(z(12.))
            .bg(gpui::rgb(0x11131a))
            .border_b_1()
            .border_color(gpui::rgba(0xffffff12))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(z(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(z(8.))
                            .child(div().text_size(z(15.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xf4f6fb)).child("Reset the Server"))
                            .child(pill_stat(badge_text.into(), badge_bg, badge_fg)),
                    )
                    .child(
                        div()
                            .text_size(z(11.))
                            .text_color(gpui::rgb(0x8b93a7))
                            .child(format!(
                                "{guild_name} • ID {}",
                                gid_opt.map(|id| id.0.to_string()).unwrap_or_default()
                            )),
                    ),
            )
            .child(
                div()
                    .id("rts-close")
                    .px(z(9.))
                    .py(z(4.))
                    .rounded(z(6.))
                    .bg(gpui::rgba(0xffffff0f))
                    .text_size(z(12.))
                    .text_color(gpui::rgb(0xb8c0d4))
                    .cursor_pointer()
                    .child("✕")
                    .on_click(move |_, _, cx| {
                        crate::ui::darkcord_popouts::close();
                        ee_close.update(cx, |_, cx| cx.notify());
                    }),
            ),
    );

    let mut body = div().p(z(14.)).flex().flex_col().gap(z(10.));

    // Backup Status Strip
    body = body.child(
        div()
            .px(z(12.))
            .py(z(10.))
            .rounded(z(10.))
            .bg(if has_backup { gpui::rgba(0x3ba55d18) } else { gpui::rgb(0x131620) })
            .border_1()
            .border_color(if has_backup { gpui::rgba(0x3ba55d55) } else { gpui::rgba(0xffffff14) })
            .flex()
            .items_center()
            .justify_between()
            .gap(z(8.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(z(4.))
                    .child(
                        div()
                            .text_size(z(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if has_backup { gpui::rgb(0x72e89d) } else { gpui::rgb(0xb4bdd1) })
                            .child(if has_backup { "Saved Backup Ready (Restore Anytime)" } else { "No Backup Cached Yet" }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(z(4.))
                            .when_some(backup.as_ref(), |d, b| {
                                d.child(pill_stat(format!("{} Roles", b.roles.len()), gpui::rgba(0x3ba55d22), gpui::rgb(0x7ce8a3)))
                                    .child(pill_stat(format!("{} Channels", b.channels.len()), gpui::rgba(0x3ba55d22), gpui::rgb(0x7ce8a3)))
                                    .child(pill_stat(format!("{} Banned", cached_banned), gpui::rgba(0xed424524), gpui::rgb(0xff8e91)))
                                    .child(pill_stat(format!("{} Kicked", cached_kicked), gpui::rgba(0xf0b23224), gpui::rgb(0xfbd06b)))
                            })
                            .when(backup.is_none(), |d| {
                                d.child(div().text_size(z(10.5)).text_color(gpui::rgb(0x8b93a7)).child("Auto-backup runs before Reset and caches member IDs."))
                            }),
                    ),
            )
            .child(
                div()
                    .id("rts-snap")
                    .px(z(10.))
                    .py(z(6.))
                    .rounded(z(7.))
                    .bg(gpui::rgba(0x3ba55d2e))
                    .border_1()
                    .border_color(gpui::rgba(0x3ba55d66))
                    .text_size(z(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gpui::rgb(0x7ef0a6))
                    .cursor_pointer()
                    .child("Snapshot")
                    .on_click(move |_, _, cx| {
                        ee_snap.update(cx, |a, cx| start_manual_backup(a, cx));
                    }),
            ),
    );

    if !is_admin {
        body = body.child(
            div()
                .p(z(12.))
                .rounded(z(9.))
                .bg(gpui::rgba(0xed424522))
                .border_1()
                .border_color(gpui::rgba(0xed424566))
                .text_size(z(12.))
                .text_color(gpui::rgb(0xff8b8e))
                .child("Admin or Server Owner permission is required for this server."),
        );
    } else if step == Step::Config {
        // Speed grid
        let mut speed_row = div().grid().grid_cols(4).gap(z(5.));
        for sp in speed_presets {
            let active = speed == sp;
            let e_sp = cx.entity();
            speed_row = speed_row.child(
                div()
                    .id(SharedString::from(format!("rts-sp-{}", sp.label())))
                    .py(z(6.))
                    .rounded(z(7.))
                    .bg(if active { gpui::rgba(0x5865f238) } else { gpui::rgb(0x0b0d12) })
                    .border_1()
                    .border_color(if active { gpui::rgb(0x5865f2) } else { gpui::rgba(0xffffff14) })
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(div().text_size(z(10.5)).font_weight(FontWeight::BOLD).text_color(if active { gpui::rgb(0xffffff) } else { gpui::rgb(0x9ba5bc) }).child(sp.label()))
                    .on_click(move |_, _, cx| {
                        STATE.with(|s| s.borrow_mut().speed = sp);
                        e_sp.update(cx, |_, cx| cx.notify());
                    }),
            );
        }

        // Member action segmented buttons
        let mk_mem_btn = |id: &'static str, title: &'static str, sub: &'static str, val: MemberAction, color: u32| {
            let active = member_action == val;
            let e_m = cx.entity();
            div()
                .id(id)
                .flex_1()
                .py(z(7.))
                .rounded(z(8.))
                .bg(if active { gpui::rgba((color << 8) | 0x33) } else { gpui::rgb(0x0b0d12) })
                .border_1()
                .border_color(if active { gpui::rgb(color) } else { gpui::rgba(0xffffff14) })
                .cursor_pointer()
                .flex()
                .flex_col()
                .items_center()
                .child(div().text_size(z(11.5)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xf0f3f9)).child(title))
                .child(div().text_size(z(9.5)).text_color(gpui::rgb(0x8b93a7)).child(sub))
                .on_click(move |_, _, cx| {
                    STATE.with(|s| s.borrow_mut().member_action = val);
                    e_m.update(cx, |_, cx| cx.notify());
                })
        };

        let mk_tog = |id: &'static str, label: &'static str, on: bool, f: fn(&mut RtsState)| {
            let e_t = cx.entity();
            div()
                .id(id)
                .flex_1()
                .px(z(10.))
                .py(z(7.))
                .rounded(z(8.))
                .bg(if on { gpui::rgba(0x3ba55d24) } else { gpui::rgb(0x0b0d12) })
                .border_1()
                .border_color(if on { gpui::rgb(0x3ba55d) } else { gpui::rgba(0xffffff14) })
                .cursor_pointer()
                .text_size(z(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if on { gpui::rgb(0x7ef0a6) } else { gpui::rgb(0x9ba5bc) })
                .child(format!("{label}: {}", if on { "ON" } else { "OFF" }))
                .on_click(move |_, _, cx| {
                    STATE.with(|s| f(&mut s.borrow_mut()));
                    e_t.update(cx, |_, cx| cx.notify());
                })
        };

        body = body.child(
            div()
                .p(z(12.))
                .rounded(z(10.))
                .bg(gpui::rgb(0x131620))
                .border_1()
                .border_color(gpui::rgba(0xffffff12))
                .flex()
                .flex_col()
                .gap(z(8.))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(div().text_size(z(10.5)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0x9ba5bc)).child("SPEED & MEMBER ACTION"))
                        .child(pill_stat(format!("{delay_label} delay"), gpui::rgba(0x5865f22a), gpui::rgb(0xaab5ff))),
                )
                .child(speed_row)
                .child(
                    div()
                        .flex()
                        .gap(z(6.))
                        .child(mk_mem_btn("rts-m-none", "Keep All", "No kicks/bans", MemberAction::None, 0x5865f2))
                        .child(mk_mem_btn("rts-m-kick", "Kick All", "Cache + invite", MemberAction::Kick, 0xf0b232))
                        .child(mk_mem_btn("rts-m-ban", "Ban All", "Cache, unban + DM", MemberAction::Ban, 0xed4245)),
                )
                .child(
                    div()
                        .flex()
                        .gap(z(6.))
                        .child(mk_tog("rts-t-ab", "Auto-Backup", auto_backup, |s| s.auto_backup = !s.auto_backup))
                        .child(mk_tog("rts-t-al", "Auto-Leave", auto_leave, |s| s.auto_leave = !s.auto_leave)),
                )
                .child(
                    div()
                        .flex()
                        .gap(z(6.))
                        .child(mk_tog("rts-t-ch", "Create Channels", create_channels, |s| s.create_channels = !s.create_channels))
                        .child(mk_tog("rts-t-rl", "Rainbow Roles", create_roles, |s| s.create_roles = !s.create_roles)),
                )
                .child(
                    div()
                        .id("rts-edit-opts")
                        .py(z(7.))
                        .rounded(z(8.))
                        .bg(gpui::rgba(0xffffff0a))
                        .border_1()
                        .border_color(gpui::rgba(0xffffff16))
                        .text_center()
                        .text_size(z(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0xdbe2f0))
                        .cursor_pointer()
                        .child("Edit Rename / Channel / Role / Message / Custom Delay...")
                        .on_click(move |_, _, cx| {
                            let s0 = new_server_name.clone();
                            let cn0 = channel_name.clone();
                            let nc0 = num_channels.to_string();
                            let msg0 = custom_message.clone();
                            let rn0 = role_name.clone();
                            let nr0 = num_roles.to_string();
                            let cd0 = format!("{custom_delay_sec:.2}");
                            ee_edit.update(cx, |_, cx| {
                                let ent = cx.entity();
                                crate::actions::open_modal(
                                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                        title: "Freshstart Options".into(),
                                        subtitle: Some("Optional rename, post-wipe names/counts, broadcast message, and custom delay (>= 0.3s)".into()),
                                        fields: vec![
                                            crate::ui::modals::Field::new("New Server Name (optional)".into(), "Keep current".into(), s0),
                                            crate::ui::modals::Field::new("Channel Name".into(), "channel".into(), cn0),
                                            crate::ui::modals::Field::new("Channel Count (1-100)".into(), "50".into(), nc0),
                                            crate::ui::modals::Field::new("Broadcast Message (@everyone)".into(), "Optional".into(), msg0),
                                            crate::ui::modals::Field::new("Role Name".into(), "role".into(), rn0),
                                            crate::ui::modals::Field::new("Role Count (1-100)".into(), "50".into(), nr0),
                                            crate::ui::modals::Field::new("Custom Delay seconds (>=0.3)".into(), "0.5".into(), cd0),
                                        ],
                                        choices: Vec::new(),
                                        choice: None,
                                        check: None,
                                        submit: "Save Options".into(),
                                        danger: false,
                                        preview: None,
                                        width: 440.,
                                        on_submit: std::rc::Rc::new(move |_, vals, _, cx| {
                                            STATE.with(|s| {
                                                let mut st = s.borrow_mut();
                                                st.new_server_name = vals.first().cloned().unwrap_or_default();
                                                st.channel_name = vals.get(1).cloned().unwrap_or_else(|| "channel".into());
                                                st.num_channels = vals.get(2).and_then(|x| x.trim().parse().ok()).unwrap_or(50).clamp(1, 100);
                                                st.custom_message = vals.get(3).cloned().unwrap_or_default();
                                                st.role_name = vals.get(4).cloned().unwrap_or_else(|| "role".into());
                                                st.num_roles = vals.get(5).and_then(|x| x.trim().parse().ok()).unwrap_or(50).clamp(1, 100);
                                                st.custom_delay_sec = vals.get(6).and_then(|x| x.trim().parse::<f64>().ok()).unwrap_or(0.5).max(0.3);
                                            });
                                            crate::actions::close_modal();
                                            ent.update(cx, |_, cx| cx.notify());
                                        }),
                                    }),
                                    None,
                                );
                            });
                        }),
                ),
        );

        // Primary Side-by-Side Buttons
        let e_c1 = cx.entity();
        let e_cr = cx.entity();
        body = body.child(
            div()
                .flex()
                .gap(z(8.))
                .child(
                    div()
                        .id("rts-btn-reset")
                        .flex_1()
                        .py(z(11.))
                        .rounded(z(10.))
                        .bg(gpui::rgb(0xc92d34))
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(div().text_size(z(13.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xffffff)).child("Reset the Server"))
                        .child(div().text_size(z(10.)).text_color(gpui::rgba(0xffffffd8)).child("Double confirmation + auto-backup"))
                        .on_click(move |_, _, cx| {
                            if !running {
                                STATE.with(|s| {
                                    let mut st = s.borrow_mut();
                                    st.final_ack = false;
                                    st.step = Step::Confirm1;
                                });
                                e_c1.update(cx, |_, cx| cx.notify());
                            }
                        }),
                )
                .child(
                    div()
                        .id("rts-btn-restore")
                        .flex_1()
                        .py(z(11.))
                        .rounded(z(10.))
                        .bg(if has_backup && !running { gpui::rgb(0x288c4a) } else { gpui::rgba(0x288c4a55) })
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(div().text_size(z(13.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xffffff)).child("Restore Server"))
                        .child(div().text_size(z(10.)).text_color(gpui::rgba(0xffffffd8)).child(if has_backup { "Rebuild, unban & DM invite" } else { "No backup yet" }))
                        .on_click(move |_, _, cx| {
                            if has_backup && !running {
                                STATE.with(|s| s.borrow_mut().step = Step::ConfirmRestore);
                                e_cr.update(cx, |_, cx| cx.notify());
                            }
                        }),
                )
                .when(running, |d| {
                    d.child(
                        div()
                            .id("rts-btn-stop")
                            .px(z(14.))
                            .py(z(11.))
                            .rounded(z(10.))
                            .bg(gpui::rgb(0xd4941a))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .text_size(z(12.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(gpui::rgb(0xffffff))
                            .child("Stop")
                            .on_click(move |_, _, cx| {
                                STATE.with(|s| s.borrow().cancel_flag.store(true, Ordering::Relaxed));
                                ee_stop.update(cx, |_, cx| cx.notify());
                            }),
                    )
                }),
        );
    } else if step == Step::Confirm1 {
        let e_back = cx.entity();
        let e_next = cx.entity();
        body = body.child(
            div()
                .p(z(13.))
                .rounded(z(11.))
                .bg(gpui::rgba(0xed42451c))
                .border_1()
                .border_color(gpui::rgba(0xed424588))
                .flex()
                .flex_col()
                .gap(z(8.))
                .child(div().text_size(z(13.5)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xff8083)).child(format!("CONFIRMATION 1 OF 2 — Reset \"{guild_name}\"?")))
                .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xe4e9f5)).child(format!(
                    "• Deletes ALL channels, ALL deletable roles, and ALL categories.\n• Member action: {}\n• Speed: {} ({delay_label} delay)\n• Create channels: {} | Rainbow roles: {} | Auto-leave: {}",
                    match member_action {
                        MemberAction::Ban => "BAN all eligible members & cache IDs for unban + invite DM",
                        MemberAction::Kick => "KICK all eligible members & cache IDs for invite DM",
                        MemberAction::None => "Keep all members",
                    },
                    speed.label(),
                    if create_channels { format!("{num_channels}x {channel_name}") } else { "No".into() },
                    if create_roles { format!("{num_roles}x {role_name}") } else { "No".into() },
                    if auto_leave { "Yes" } else { "No" }
                )))
                .child(
                    div()
                        .p(z(9.))
                        .rounded(z(8.))
                        .bg(if auto_backup { gpui::rgba(0x3ba55d24) } else { gpui::rgba(0xf0b23224) })
                        .border_1()
                        .border_color(if auto_backup { gpui::rgba(0x3ba55d66) } else { gpui::rgba(0xf0b23266) })
                        .text_size(z(11.5))
                        .text_color(gpui::rgb(0xe2f8e9))
                        .child(if auto_backup {
                            "Restore Guarantee: Auto-Backup is ON. Before deleting anything, your server name, roles, channels, permissions, and removed member IDs are saved so you can hit Restore Server anytime to bring everything back, unban cached members, and DM them a fresh invite."
                        } else {
                            "WARNING: Auto-Backup is OFF. Turn it ON unless you already saved a backup."
                        }),
                )
                .child(
                    div()
                        .flex()
                        .gap(z(8.))
                        .child(div().id("rts-c1-back").flex_1().py(z(9.)).rounded(z(8.)).bg(gpui::rgb(0x1f2432)).text_center().text_size(z(12.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xe4e9f4)).cursor_pointer().child("Go Back").on_click(move |_, _, cx| {
                            STATE.with(|s| s.borrow_mut().step = Step::Config);
                            e_back.update(cx, |_, cx| cx.notify());
                        }))
                        .child(div().id("rts-c1-next").flex_1().py(z(9.)).rounded(z(8.)).bg(gpui::rgb(0xc92d34)).text_center().text_size(z(12.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xffffff)).cursor_pointer().child("Continue to Final Confirmation").on_click(move |_, _, cx| {
                            STATE.with(|s| s.borrow_mut().step = Step::Confirm2);
                            e_next.update(cx, |_, cx| cx.notify());
                        })),
                ),
        );
    } else if step == Step::Confirm2 {
        let e_back = cx.entity();
        let e_ack = cx.entity();
        body = body.child(
            div()
                .p(z(13.))
                .rounded(z(11.))
                .bg(gpui::rgba(0xed42452b))
                .border_1()
                .border_color(gpui::rgb(0xed4245))
                .flex()
                .flex_col()
                .gap(z(8.))
                .child(div().text_size(z(14.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xff8083)).child(format!("FINAL CONFIRMATION (2 OF 2) — Wipe \"{guild_name}\"?")))
                .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xe4e9f5)).child(
                    "• Old message history inside deleted channels cannot be recovered by Discord.\n• You can click Restore Server right next to Reset at ANY point to rebuild the saved server, unban cached banned members, and send out a new invite."
                ))
                .child(
                    div()
                        .id("rts-ack")
                        .p(z(9.))
                        .rounded(z(8.))
                        .bg(if final_ack { gpui::rgba(0xed42452a) } else { gpui::rgba(0x00000044) })
                        .border_1()
                        .border_color(if final_ack { gpui::rgb(0xed4245) } else { gpui::rgba(0xffffff22) })
                        .cursor_pointer()
                        .text_size(z(11.5))
                        .text_color(gpui::rgb(0xf0f3f9))
                        .child(format!(
                            "{} I understand what Reset the Server will do and that I can hit Restore Server anytime.",
                            if final_ack { "☑" } else { "☐" }
                        ))
                        .on_click(move |_, _, cx| {
                            STATE.with(|s| {
                                let mut st = s.borrow_mut();
                                st.final_ack = !st.final_ack;
                            });
                            e_ack.update(cx, |_, cx| cx.notify());
                        }),
                )
                .child(
                    div()
                        .flex()
                        .gap(z(8.))
                        .child(div().id("rts-c2-back").flex_1().py(z(9.)).rounded(z(8.)).bg(gpui::rgb(0x1f2432)).text_center().text_size(z(12.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xe4e9f4)).cursor_pointer().child("Cancel").on_click(move |_, _, cx| {
                            STATE.with(|s| s.borrow_mut().step = Step::Config);
                            e_back.update(cx, |_, cx| cx.notify());
                        }))
                        .child(
                            div()
                                .id("rts-c2-go")
                                .flex_1()
                                .py(z(9.))
                                .rounded(z(8.))
                                .bg(if final_ack { gpui::rgb(0xc92d34) } else { gpui::rgba(0xc92d3455) })
                                .text_center()
                                .text_size(z(12.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(gpui::rgb(0xffffff))
                                .cursor_pointer()
                                .child("YES, RESET SERVER NOW")
                                .on_click(move |_, _, cx| {
                                    if final_ack {
                                        STATE.with(|s| s.borrow_mut().step = Step::Config);
                                        ee_start.update(cx, |a, cx| start_freshstart(a, cx));
                                    }
                                }),
                        ),
                ),
        );
    } else if step == Step::ConfirmRestore {
        let e_back = cx.entity();
        body = body.child(
            div()
                .p(z(13.))
                .rounded(z(11.))
                .bg(gpui::rgba(0x3ba55d20))
                .border_1()
                .border_color(gpui::rgba(0x3ba55d77))
                .flex()
                .flex_col()
                .gap(z(8.))
                .child(div().text_size(z(13.5)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0x74e89e)).child("Confirm Restore from Backup"))
                .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xe2f8e9)).child(format!(
                    "• Cleans current channels & deletable roles.\n• Restores name, roles, categories, channels, and permissions.\n• Unbans {cached_banned} cached banned member(s).\n• Creates a permanent invite and attempts to DM cached banned/kicked members."
                )))
                .child(
                    div()
                        .flex()
                        .gap(z(8.))
                        .child(div().id("rts-cr-back").flex_1().py(z(9.)).rounded(z(8.)).bg(gpui::rgb(0x1f2432)).text_center().text_size(z(12.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xe4e9f4)).cursor_pointer().child("Cancel").on_click(move |_, _, cx| {
                            STATE.with(|s| s.borrow_mut().step = Step::Config);
                            e_back.update(cx, |_, cx| cx.notify());
                        }))
                        .child(div().id("rts-cr-go").flex_1().py(z(9.)).rounded(z(8.)).bg(gpui::rgb(0x288c4a)).text_center().text_size(z(12.)).font_weight(FontWeight::BOLD).text_color(gpui::rgb(0xffffff)).cursor_pointer().child("Start Restore Now").on_click(move |_, _, cx| {
                            STATE.with(|s| s.borrow_mut().step = Step::Config);
                            ee_restore.update(cx, |a, cx| start_restore(a, cx));
                        })),
                ),
        );
    }

    // Invite Banner
    if let Some(inv) = last_invite {
        let inv_copy = inv.clone();
        body = body.child(
            div()
                .px(z(11.))
                .py(z(7.))
                .rounded(z(8.))
                .bg(gpui::rgba(0x5865f22b))
                .border_1()
                .border_color(gpui::rgba(0x5865f277))
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(z(11.5)).text_color(gpui::rgb(0xc6cfff)).child(format!("New Invite: {inv}")))
                .child(
                    div()
                        .id("rts-copy-inv")
                        .px(z(9.))
                        .py(z(4.))
                        .rounded(z(6.))
                        .bg(gpui::rgba(0x3ba55d33))
                        .text_size(z(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0x7ef0a6))
                        .cursor_pointer()
                        .child("Copy")
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(inv_copy.clone()));
                            ee_copy.update(cx, |a, cx| a.parity_toast("Invite link copied!", cx));
                        }),
                ),
        );
    }

    // Activity Console + Progress Bar
    if running || progress > 0 || !logs.is_empty() {
        let mut log_list = div().id("rts-log-list").p(z(9.)).max_h(z(150.)).overflow_y_scroll().flex().flex_col().gap(z(2.));
        for entry in logs.iter().rev().take(60).rev() {
            let col = match entry.kind {
                LogKind::Ok => gpui::rgb(0x69e496),
                LogKind::Err => gpui::rgb(0xff7a7d),
                LogKind::Warn => gpui::rgb(0xfbd06b),
                LogKind::Info => gpui::rgb(0x9ea9ff),
            };
            log_list = log_list.child(div().text_size(z(10.5)).text_color(col).child(entry.text.clone()));
        }
        body = body.child(
            div()
                .rounded(z(9.))
                .bg(gpui::rgb(0x080a0e))
                .border_1()
                .border_color(gpui::rgba(0xffffff14))
                .overflow_hidden()
                .child(
                    div()
                        .px(z(10.))
                        .py(z(5.))
                        .bg(gpui::rgb(0x10131b))
                        .flex()
                        .justify_between()
                        .text_size(z(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(gpui::rgb(0x8b93a7))
                        .child(if running { if mode == Some("restore") { "RESTORING SERVER" } else { "RESETTING SERVER" } } else { "ACTIVITY LOG" })
                        .child(format!("{progress}%")),
                )
                .child(
                    div().w_full().h(z(4.)).bg(gpui::rgba(0xffffff0f)).child(
                        div()
                            .h_full()
                            .w(gpui::relative(progress as f32 / 100.0))
                            .bg(if mode == Some("reset") { gpui::rgb(0xed4245) } else { gpui::rgb(0x3ba55d) }),
                    ),
                )
                .child(log_list),
        );
    }

    card.child(body).into_any_element()
}
