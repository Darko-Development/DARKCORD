use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder};
use phoenix_api::{
    models::Snowflake,
    rest::{
        guild_manage::{AdminCall, GuildEdit, RoleEdit},
        guild_server::ServerCall,
    },
};
use phoenix_backend::{
    backend::Backend,
    types::actions::{ActionReply, ActionRequest},
};
use serde_json::Value;

use crate::{app::PhoenixApp, model::Id};

pub const RATE_LIMIT_OPTIONS: &[(&str, u64)] = &[
    ("Default (300ms - 500ms)", 0),
    ("1 second", 1_000),
    ("2 seconds", 2_000),
    ("3 seconds", 3_000),
    ("5 seconds", 5_000),
    ("7 seconds", 7_000),
    ("10 seconds", 10_000),
];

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

struct ClonerState {
    source_id: Option<Id>,
    target_id: Option<Id>,
    source_open: bool,
    target_open: bool,
    rate_open: bool,
    guild_settings: bool,
    roles: bool,
    clear_roles: bool,
    channels: bool,
    no_delete_channels: bool,
    permissions: bool,
    bots: bool,
    running: bool,
    progress: u8,
    logs: Vec<LogEntry>,
    cancel_flag: Arc<AtomicBool>,
}

impl Default for ClonerState {
    fn default() -> Self {
        Self {
            source_id: None,
            target_id: None,
            source_open: false,
            target_open: false,
            rate_open: false,
            guild_settings: true,
            roles: true,
            clear_roles: true,
            channels: true,
            no_delete_channels: false,
            permissions: true,
            bots: true,
            running: false,
            progress: 0,
            logs: Vec::new(),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }
}

thread_local! {
    static STATE: RefCell<ClonerState> = RefCell::new(ClonerState::default());
}

fn z(v: f32) -> gpui::Pixels {
    gpui::px(v)
}

pub fn set_source(guild: Id) {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.source_id = Some(guild);
        st.source_open = false;
    });
}

fn get_rate_limit_ms() -> u64 {
    let h = phoenix_darkcord::host().read();
    h.config()
        .get_value("serverCloner", "rateLimitMs")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
}

fn set_rate_limit_ms(ms: u64) {
    let mut h = phoenix_darkcord::host().write();
    h.config_mut().set_value("serverCloner", "rateLimitMs", serde_json::json!(ms));
    let _ = h.save_config();
}

fn has_admin(app: &PhoenixApp, guild_id: Id) -> bool {
    if let Some(g) = app.guilds.iter().find(|g| g.id == guild_id) {
        if g.owner == Some(app.me.id) {
            return true;
        }
    }
    phoenix_backend::perms::has_perm(app.backend.guild_permissions(guild_id), phoenix_backend::perms::ADMINISTRATOR)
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

async fn wait_rate(base_ms: u64, rate_limit_ms: u64, cx: &gpui::AsyncApp) {
    let ms = base_ms.max(rate_limit_ms);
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
            return Err("Cancelled".into());
        }
        match backend.action(ActionRequest::Admin(call.clone())).await {
            Ok(ActionReply::Json(v)) => return Ok(v),
            Ok(_) => return Ok(Value::Null),
            Err(e) => {
                let msg = e.0;
                let lower = msg.to_ascii_lowercase();
                if (lower.contains("429") || lower.contains("rate limit") || lower.contains("too many")) && attempt < 3 {
                    cx.background_executor().timer(Duration::from_millis(2_500)).await;
                    continue;
                }
                return Err(msg);
            }
        }
    }
    Err("Rate limit retries exhausted".into())
}

fn map_overwrites(overwrites: Option<&Value>, role_map: &HashMap<String, String>) -> Option<Value> {
    let arr = overwrites?.as_array()?;
    let mapped: Vec<Value> = arr
        .iter()
        .filter_map(|ow| {
            let id = ow.get("id")?.as_str()?;
            let target_id = role_map.get(id)?;
            Some(serde_json::json!({
                "id": target_id,
                "type": ow.get("type").and_then(|v| v.as_u64()).unwrap_or(0),
                "allow": ow.get("allow").and_then(|v| v.as_str()).unwrap_or("0"),
                "deny": ow.get("deny").and_then(|v| v.as_str()).unwrap_or("0"),
            }))
        })
        .collect();
    if mapped.is_empty() { None } else { Some(Value::Array(mapped)) }
}

fn start_clone(app: &mut PhoenixApp, cx: &mut Context<PhoenixApp>) {
    let snapshot = STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.running {
            return None;
        }
        let Some(src) = st.source_id else {
            st.logs.push(LogEntry { text: "Select a source server first.".into(), kind: LogKind::Err });
            return None;
        };
        let Some(dst) = st.target_id else {
            st.logs.push(LogEntry { text: "Select a target server first.".into(), kind: LogKind::Err });
            return None;
        };
        if src == dst {
            st.logs.push(LogEntry { text: "Source and target cannot be identical!".into(), kind: LogKind::Err });
            return None;
        }
        st.running = true;
        st.progress = 0;
        st.logs.clear();
        st.cancel_flag = Arc::new(AtomicBool::new(false));
        Some((
            src,
            dst,
            st.guild_settings,
            st.roles,
            st.clear_roles,
            st.channels,
            st.no_delete_channels,
            st.permissions,
            st.bots,
            get_rate_limit_ms(),
            st.cancel_flag.clone(),
        ))
    });

    let Some((
        source_id,
        target_id,
        do_settings,
        do_roles,
        clear_roles,
        do_channels,
        no_delete_channels,
        do_perms,
        do_bots,
        rate_limit_ms,
        cancel,
    )) = snapshot
    else {
        cx.notify();
        return;
    };

    let backend = app.backend.clone();
    let source_name = app
        .guilds
        .iter()
        .find(|g| g.id == source_id)
        .map(|g| g.name.to_string())
        .unwrap_or_else(|| source_id.0.to_string());

    // Collect cached bots from source guild and existing target member IDs
    let mut source_bots: BTreeMap<u64, String> = BTreeMap::new();
    if do_bots {
        if let Some(members) = app.members.get(&source_id) {
            for m in members {
                if let Some(u) = app.users.get(&m.user) {
                    if u.bot {
                        source_bots.insert(u.id.0, u.name.to_string());
                    }
                }
            }
        }
    }
    let target_member_ids: std::collections::HashSet<u64> = app
        .members
        .get(&target_id)
        .map(|ms| ms.iter().map(|m| m.user.0).collect())
        .unwrap_or_default();

    cx.spawn(async move |this, cx| {
        let mut total_steps = 0u8;
        if do_settings { total_steps += 1; }
        if do_roles { total_steps += 1; }
        if do_channels { total_steps += 1; }
        if do_bots { total_steps += 1; }
        let total_steps = total_steps.max(1);
        let mut done_steps = 0u8;

        let refresh = |this: &gpui::WeakEntity<PhoenixApp>, cx: &mut gpui::AsyncApp| {
            let _ = this.update(cx, |_, cx| cx.notify());
        };
        let advance = |name: &str, done: &mut u8, this: &gpui::WeakEntity<PhoenixApp>, cx: &mut gpui::AsyncApp| {
            *done += 1;
            let pct = ((*done as u16 * 100) / total_steps as u16).min(100) as u8;
            STATE.with(|s| s.borrow_mut().progress = pct);
            push_log(format!("── {name} finished ({done}/{total_steps})"), LogKind::Info);
            let _ = this.update(cx, |_, cx| cx.notify());
        };

        push_log(format!("Cloning \"{source_name}\" -> target server (rate delay: {rate_limit_ms}ms)..."), LogKind::Info);
        refresh(&this, cx);

        let src_sf = Snowflake(source_id.0);
        let dst_sf = Snowflake(target_id.0);

        // 1. Server settings
        if do_settings && !cancel.load(Ordering::Relaxed) {
            push_log("Copying server settings...", LogKind::Info);
            refresh(&this, cx);
            match admin_call(&backend, AdminCall::Guild { guild: src_sf }, &cancel, cx).await {
                Ok(g) => {
                    let edit = GuildEdit {
                        name: g.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()),
                        description: g.get("description").and_then(|v| v.as_str()).map(|s| s.to_string()),
                        afk_timeout: g.get("afk_timeout").and_then(|v| v.as_u64()).map(|v| v as u32),
                        default_notifications: g.get("default_message_notifications").and_then(|v| v.as_u64()).map(|v| v as u8),
                        ..Default::default()
                    };
                    match admin_call(&backend, AdminCall::EditGuild { guild: dst_sf, edit }, &cancel, cx).await {
                        Ok(_) => push_log("Settings copied (name, description, etc.)", LogKind::Ok),
                        Err(e) => push_log(format!("Settings error: {e}"), LogKind::Err),
                    }
                }
                Err(e) => push_log(format!("Settings fetch error: {e}"), LogKind::Err),
            }
            wait_rate(500, rate_limit_ms, cx).await;
            advance("Settings", &mut done_steps, &this, cx);
        }

        // 2. Roles
        let mut role_map: HashMap<String, String> = HashMap::new();
        if do_roles && !cancel.load(Ordering::Relaxed) {
            push_log("Copying roles...", LogKind::Info);
            refresh(&this, cx);
            let src_roles = admin_call(&backend, AdminCall::Roles { guild: src_sf }, &cancel, cx).await;
            let dst_roles = admin_call(&backend, AdminCall::Roles { guild: dst_sf }, &cancel, cx).await;
            match (src_roles, dst_roles) {
                (Ok(Value::Array(s_roles)), Ok(Value::Array(d_roles))) => {
                    if clear_roles {
                        push_log("Cleaning up existing roles in target server...", LogKind::Warn);
                        refresh(&this, cx);
                        for r in &d_roles {
                            if cancel.load(Ordering::Relaxed) { break; }
                            let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let managed = r.get("managed").and_then(|v| v.as_bool()).unwrap_or(false);
                            if name == "@everyone" || managed { continue; }
                            if let Some(rid) = r.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                                let _ = admin_call(&backend, AdminCall::DeleteRole { guild: dst_sf, role: Snowflake(rid) }, &cancel, cx).await;
                                wait_rate(300, rate_limit_ms, cx).await;
                            }
                        }
                    }

                    if let (Some(se), Some(de)) = (
                        s_roles.iter().find(|r| r.get("name").and_then(|v| v.as_str()) == Some("@everyone")),
                        d_roles.iter().find(|r| r.get("name").and_then(|v| v.as_str()) == Some("@everyone")),
                    ) {
                        if let (Some(sid), Some(did)) = (se.get("id").and_then(|v| v.as_str()), de.get("id").and_then(|v| v.as_str())) {
                            role_map.insert(sid.to_string(), did.to_string());
                            if do_perms {
                                if let (Ok(did_u), Some(perms)) = (did.parse::<u64>(), se.get("permissions").and_then(|v| v.as_str()).and_then(|p| p.parse::<u64>().ok())) {
                                    let _ = admin_call(&backend, AdminCall::EditRole {
                                        guild: dst_sf,
                                        role: Snowflake(did_u),
                                        edit: RoleEdit { permissions: Some(perms), ..Default::default() },
                                    }, &cancel, cx).await;
                                }
                            }
                        }
                    }

                    let mut sorted: Vec<&Value> = s_roles
                        .iter()
                        .filter(|r| r.get("name").and_then(|v| v.as_str()) != Some("@everyone"))
                        .collect();
                    sorted.sort_by_key(|r| std::cmp::Reverse(r.get("position").and_then(|v| v.as_i64()).unwrap_or(0)));

                    let mut positions: Vec<(Snowflake, i32)> = Vec::new();
                    for r in &sorted {
                        if cancel.load(Ordering::Relaxed) { break; }
                        let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("role").to_string();
                        let edit = RoleEdit {
                            name: Some(name.clone()),
                            color: r.get("color").and_then(|v| v.as_u64()).map(|v| v as u32),
                            hoist: r.get("hoist").and_then(|v| v.as_bool()),
                            mentionable: r.get("mentionable").and_then(|v| v.as_bool()),
                            permissions: if do_perms {
                                r.get("permissions").and_then(|v| v.as_str()).and_then(|p| p.parse::<u64>().ok())
                            } else { None },
                            ..Default::default()
                        };
                        match admin_call(&backend, AdminCall::CreateRole { guild: dst_sf, edit }, &cancel, cx).await {
                            Ok(created) => {
                                if let (Some(old_id), Some(new_id)) = (
                                    r.get("id").and_then(|v| v.as_str()),
                                    created.get("id").and_then(|v| v.as_str()),
                                ) {
                                    role_map.insert(old_id.to_string(), new_id.to_string());
                                    if let Ok(nid) = new_id.parse::<u64>() {
                                        let pos = r.get("position").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                        positions.push((Snowflake(nid), pos));
                                    }
                                }
                                push_log(format!("  Role created: {name}"), LogKind::Ok);
                            }
                            Err(e) => push_log(format!("  Role error \"{name}\": {e}"), LogKind::Err),
                        }
                        refresh(&this, cx);
                        wait_rate(300, rate_limit_ms, cx).await;
                    }
                    if !positions.is_empty() && !cancel.load(Ordering::Relaxed) {
                        let _ = admin_call(&backend, AdminCall::ReorderRoles { guild: dst_sf, order: positions }, &cancel, cx).await;
                    }
                }
                (Err(e), _) | (_, Err(e)) => push_log(format!("Roles error: {e}"), LogKind::Err),
                _ => push_log("Unexpected roles payload", LogKind::Err),
            }
            wait_rate(500, rate_limit_ms, cx).await;
            advance("Roles", &mut done_steps, &this, cx);
        }

        if !do_roles && do_channels && do_perms {
            role_map.entry(source_id.0.to_string()).or_insert_with(|| target_id.0.to_string());
        }

        // 3. Channels
        if do_channels && !cancel.load(Ordering::Relaxed) {
            push_log("Copying channels...", LogKind::Info);
            refresh(&this, cx);
            match admin_call(&backend, AdminCall::Server(ServerCall::Channels { guild: src_sf }), &cancel, cx).await {
                Ok(Value::Array(src_channels)) => {
                    if !no_delete_channels {
                        if let Ok(Value::Array(dst_channels)) = admin_call(&backend, AdminCall::Server(ServerCall::Channels { guild: dst_sf }), &cancel, cx).await {
                            for ch in &dst_channels {
                                if cancel.load(Ordering::Relaxed) { break; }
                                if let Some(cid) = ch.get("id").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                                    let _ = admin_call(&backend, AdminCall::DeleteChannel { channel: Snowflake(cid) }, &cancel, cx).await;
                                    wait_rate(300, rate_limit_ms, cx).await;
                                }
                            }
                            push_log("Existing channels deleted", LogKind::Warn);
                            refresh(&this, cx);
                        }
                    }

                    let mut cats: Vec<&Value> = src_channels.iter().filter(|c| c.get("type").and_then(|v| v.as_u64()) == Some(4)).collect();
                    cats.sort_by_key(|c| c.get("position").and_then(|v| v.as_i64()).unwrap_or(0));
                    let mut non_cats: Vec<&Value> = src_channels.iter().filter(|c| c.get("type").and_then(|v| v.as_u64()) != Some(4)).collect();
                    non_cats.sort_by_key(|c| c.get("position").and_then(|v| v.as_i64()).unwrap_or(0));

                    let mut ch_map: HashMap<String, String> = HashMap::new();
                    for cat in cats {
                        if cancel.load(Ordering::Relaxed) { break; }
                        let name = cat.get("name").and_then(|v| v.as_str()).unwrap_or("category");
                        let mut body = serde_json::json!({
                            "name": name,
                            "type": 4,
                            "position": cat.get("position").and_then(|v| v.as_i64()).unwrap_or(0),
                        });
                        if do_perms {
                            if let Some(ow) = map_overwrites(cat.get("permission_overwrites"), &role_map) {
                                body["permission_overwrites"] = ow;
                            }
                        }
                        match admin_call(&backend, AdminCall::CreateRawChannel { guild: dst_sf, body }, &cancel, cx).await {
                            Ok(created) => {
                                if let (Some(old_id), Some(new_id)) = (cat.get("id").and_then(|v| v.as_str()), created.get("id").and_then(|v| v.as_str())) {
                                    ch_map.insert(old_id.to_string(), new_id.to_string());
                                }
                                push_log(format!("  Category created: {name}"), LogKind::Ok);
                            }
                            Err(e) => push_log(format!("  Category error \"{name}\": {e}"), LogKind::Err),
                        }
                        refresh(&this, cx);
                        wait_rate(500, rate_limit_ms, cx).await;
                    }

                    for ch in non_cats {
                        if cancel.load(Ordering::Relaxed) { break; }
                        let name = ch.get("name").and_then(|v| v.as_str()).unwrap_or("channel");
                        let ctype = ch.get("type").and_then(|v| v.as_u64()).unwrap_or(0);
                        let mut body = serde_json::json!({
                            "name": name,
                            "type": ctype,
                            "position": ch.get("position").and_then(|v| v.as_i64()).unwrap_or(0),
                            "nsfw": ch.get("nsfw").and_then(|v| v.as_bool()).unwrap_or(false),
                        });
                        if let Some(t) = ch.get("topic").and_then(|v| v.as_str()) { body["topic"] = Value::String(t.to_string()); }
                        if let Some(b) = ch.get("bitrate").and_then(|v| v.as_u64()) { body["bitrate"] = serde_json::json!(b); }
                        if let Some(u) = ch.get("user_limit").and_then(|v| v.as_u64()) { body["user_limit"] = serde_json::json!(u); }
                        if let Some(s) = ch.get("rate_limit_per_user").and_then(|v| v.as_u64()) { body["rate_limit_per_user"] = serde_json::json!(s); }
                        if let Some(pid) = ch.get("parent_id").and_then(|v| v.as_str()).and_then(|p| ch_map.get(p)) {
                            body["parent_id"] = Value::String(pid.clone());
                        }
                        if do_perms {
                            if let Some(ow) = map_overwrites(ch.get("permission_overwrites"), &role_map) {
                                body["permission_overwrites"] = ow;
                            }
                        }
                        match admin_call(&backend, AdminCall::CreateRawChannel { guild: dst_sf, body }, &cancel, cx).await {
                            Ok(_) => push_log(format!("  Channel created: #{name}"), LogKind::Ok),
                            Err(e) => push_log(format!("  Channel error \"#{name}\": {e}"), LogKind::Err),
                        }
                        refresh(&this, cx);
                        wait_rate(500, rate_limit_ms, cx).await;
                    }
                }
                Err(e) => push_log(format!("Channels error: {e}"), LogKind::Err),
                _ => push_log("Unexpected channels payload", LogKind::Err),
            }
            wait_rate(500, rate_limit_ms, cx).await;
            advance("Channels", &mut done_steps, &this, cx);
        }

        // 4. Public bots
        if do_bots && !cancel.load(Ordering::Relaxed) {
            push_log("Scanning cached bots in source server...", LogKind::Info);
            refresh(&this, cx);
            if source_bots.is_empty() {
                push_log("No cached bots found in source server", LogKind::Warn);
            } else {
                let mut added = 0usize;
                for (bot_id, bot_name) in &source_bots {
                    if cancel.load(Ordering::Relaxed) { break; }
                    if target_member_ids.contains(bot_id) {
                        push_log(format!("  Bot already in target: {bot_name}"), LogKind::Info);
                        continue;
                    }
                    let cid = Snowflake(*bot_id);
                    match admin_call(&backend, AdminCall::OAuth2AuthorizeInfo { client_id: cid }, &cancel, cx).await {
                        Ok(info) => {
                            let is_public = info.get("application").and_then(|a| a.get("bot_public")).and_then(|b| b.as_bool()).unwrap_or(true);
                            if !is_public {
                                push_log(format!("  Bot \"{bot_name}\" is private (cannot be cloned)"), LogKind::Warn);
                            } else {
                                match admin_call(&backend, AdminCall::OAuth2AuthorizeBot { client_id: cid, guild: dst_sf, permissions: "8".into() }, &cancel, cx).await {
                                    Ok(_) => {
                                        added += 1;
                                        push_log(format!("  Public bot added: {bot_name}"), LogKind::Ok);
                                    }
                                    Err(e) => {
                                        let url = format!("https://discord.com/oauth2/authorize?client_id={bot_id}&scope=bot&permissions=8&guild_id={}", target_id.0);
                                        push_log(format!("  Bot \"{bot_name}\" needs manual invite/CAPTCHA ({e}): {url}"), LogKind::Warn);
                                    }
                                }
                            }
                        }
                        Err(e) => push_log(format!("  Bot \"{bot_name}\" lookup error: {e}"), LogKind::Err),
                    }
                    refresh(&this, cx);
                    wait_rate(1_000, rate_limit_ms, cx).await;
                }
                push_log(format!("{added}/{} public bot(s) added", source_bots.len()), LogKind::Ok);
            }
            wait_rate(500, rate_limit_ms, cx).await;
            advance("Bots", &mut done_steps, &this, cx);
        }

        let was_cancelled = cancel.load(Ordering::Relaxed);
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.running = false;
            st.progress = 100;
        });
        if was_cancelled {
            push_log("═══ Cloning cancelled! ═══", LogKind::Warn);
        } else {
            push_log("═══ Cloning finished! ═══", LogKind::Ok);
        }
        let _ = this.update(cx, |a, cx| {
            a.parity_toast(if was_cancelled { "Cloning cancelled." } else { "Server cloning finished!" }, cx);
            cx.notify();
        });
    })
    .detach();
}

pub fn render(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let e_cl = cx.entity();
    let e_save = cx.entity();
    let e_start = cx.entity();
    let e_stop = cx.entity();
    let e_src = cx.entity();
    let e_dst = cx.entity();
    let e_rate = cx.entity();

    let mut all_guilds: Vec<(Id, String)> = app.guilds.iter().map(|g| (g.id, g.name.to_string())).collect();
    all_guilds.sort_by(|a, b| a.1.cmp(&b.1));

    let admin_guilds: Vec<(Id, String)> = all_guilds.iter().filter(|(id, _)| has_admin(app, *id)).cloned().collect();

    let st = STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.source_id.is_none() {
            st.source_id = app.sel.guild.or_else(|| all_guilds.first().map(|g| g.0));
        }
        if st.target_id.is_none() {
            st.target_id = admin_guilds.first().map(|g| g.0);
        }
        (
            st.source_id,
            st.target_id,
            st.source_open,
            st.target_open,
            st.rate_open,
            st.guild_settings,
            st.roles,
            st.clear_roles,
            st.channels,
            st.no_delete_channels,
            st.permissions,
            st.bots,
            st.running,
            st.progress,
            st.logs.clone(),
        )
    });
    let (
        source_id,
        target_id,
        source_open,
        target_open,
        rate_open,
        opt_settings,
        opt_roles,
        opt_clear_roles,
        opt_channels,
        opt_no_del_ch,
        opt_perms,
        opt_bots,
        running,
        progress,
        logs,
    ) = st;

    let rate_ms = get_rate_limit_ms();
    let rate_idx = RATE_LIMIT_OPTIONS.iter().position(|(_, ms)| *ms == rate_ms).unwrap_or(0);
    let rate_labels: Vec<SharedString> = RATE_LIMIT_OPTIONS.iter().map(|(l, _)| SharedString::from(*l)).collect();

    let src_labels: Vec<SharedString> = if all_guilds.is_empty() {
        vec!["No servers".into()]
    } else {
        all_guilds.iter().map(|(_, n)| SharedString::from(n.clone())).collect()
    };
    let src_idx = source_id.and_then(|id| all_guilds.iter().position(|(gid, _)| *gid == id)).unwrap_or(0);

    let dst_labels: Vec<SharedString> = if admin_guilds.is_empty() {
        vec!["No ADMIN server".into()]
    } else {
        admin_guilds.iter().map(|(_, n)| SharedString::from(n.clone())).collect()
    };
    let dst_idx = target_id.and_then(|id| admin_guilds.iter().position(|(gid, _)| *gid == id)).unwrap_or(0);

    let src_list_for_pick = all_guilds.clone();
    let dst_list_for_pick = admin_guilds.clone();

    let e_opt = cx.entity();
    let opt_pill = |id: &'static str, label: &'static str, on: bool, toggle: fn(&mut ClonerState)| -> AnyElement {
        let e_t = e_opt.clone();
        div()
            .id(id)
            .px(z(8.))
            .py(z(5.))
            .rounded(z(6.))
            .cursor_pointer()
            .bg(if on { gpui::rgba(0x5865f244) } else { gpui::rgba(0xffffff0c) })
            .border_1()
            .border_color(if on { gpui::rgb(0x5865f2) } else { gpui::rgba(0xffffff1a) })
            .text_size(z(10.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if on { gpui::rgb(0xffffff) } else { gpui::rgb(0xb8b2c8) })
            .child(format!("{}: {}", label, if on { "ON" } else { "OFF" }))
            .on_click(move |_, _, cx| {
                STATE.with(|s| {
                    let mut st = s.borrow_mut();
                    if !st.running {
                        toggle(&mut st);
                    }
                });
                e_t.update(cx, |_, cx| cx.notify());
            })
            .into_any_element()
    };

    let src_dropdown = phoenix_modals_ui::settings_form::dropdown(
        "dcp-scl-src",
        src_labels,
        src_idx,
        source_open,
        Rc::new(|_| STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.source_open = !st.source_open;
            st.target_open = false;
            st.rate_open = false;
        })),
        Rc::new(move |i, _, cx| {
            STATE.with(|s| {
                let mut st = s.borrow_mut();
                st.source_open = false;
                if let Some((gid, _)) = src_list_for_pick.get(i) {
                    st.source_id = Some(*gid);
                }
            });
            e_src.update(cx, |_, cx| cx.notify());
        }),
        cx,
    );

    let dst_dropdown = phoenix_modals_ui::settings_form::dropdown(
        "dcp-scl-dst",
        dst_labels,
        dst_idx,
        target_open,
        Rc::new(|_| STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.target_open = !st.target_open;
            st.source_open = false;
            st.rate_open = false;
        })),
        Rc::new(move |i, _, cx| {
            STATE.with(|s| {
                let mut st = s.borrow_mut();
                st.target_open = false;
                if let Some((gid, _)) = dst_list_for_pick.get(i) {
                    st.target_id = Some(*gid);
                }
            });
            e_dst.update(cx, |_, cx| cx.notify());
        }),
        cx,
    );

    let rate_dropdown = phoenix_modals_ui::settings_form::dropdown(
        "dcp-scl-rate",
        rate_labels,
        rate_idx,
        rate_open,
        Rc::new(|_| STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.rate_open = !st.rate_open;
            st.source_open = false;
            st.target_open = false;
        })),
        Rc::new(move |i, _, cx| {
            STATE.with(|s| s.borrow_mut().rate_open = false);
            if let Some((_, ms)) = RATE_LIMIT_OPTIONS.get(i) {
                set_rate_limit_ms(*ms);
            }
            e_rate.update(cx, |_, cx| cx.notify());
        }),
        cx,
    );

    let snapshot_gid = source_id;
    let snapshot_json = snapshot_gid
        .and_then(|gid| app.guilds.iter().find(|g| g.id == gid))
        .map(|g| {
            let mut names: Vec<String> = app.channels.values().filter(|c| c.guild == Some(g.id)).map(|c| c.name.to_string()).collect();
            names.sort();
            serde_json::to_string_pretty(&serde_json::json!({
                "name": g.name.to_string(),
                "guild_id": g.id.0.to_string(),
                "channel_count": names.len(),
                "channels": names,
            }))
            .unwrap_or_default()
        })
        .unwrap_or_default();

    let mut body = div()
        .flex()
        .flex_col()
        .gap(z(8.))
        .child(div().text_size(z(10.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xb8b2c8)).child("Source server"))
        .child(src_dropdown)
        .child(div().text_size(z(10.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xb8b2c8)).child("Target server (ADMIN required)"))
        .child(dst_dropdown)
        .child(div().text_size(z(10.)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgb(0xb8b2c8)).child("Rate limit delay"))
        .child(rate_dropdown)
        .child(
            div().flex().flex_wrap().gap(z(4.))
                .child(opt_pill("dcp-scl-o-set", "Settings", opt_settings, |s| s.guild_settings = !s.guild_settings))
                .child(opt_pill("dcp-scl-o-rol", "Roles", opt_roles, |s| s.roles = !s.roles))
                .child(opt_pill("dcp-scl-o-crl", "Clear Roles", opt_clear_roles, |s| s.clear_roles = !s.clear_roles))
                .child(opt_pill("dcp-scl-o-ch", "Channels", opt_channels, |s| s.channels = !s.channels))
                .child(opt_pill("dcp-scl-o-kch", "Keep Channels", opt_no_del_ch, |s| s.no_delete_channels = !s.no_delete_channels))
                .child(opt_pill("dcp-scl-o-prm", "Perms", opt_perms, |s| s.permissions = !s.permissions))
                .child(opt_pill("dcp-scl-o-bot", "Public Bots", opt_bots, |s| s.bots = !s.bots)),
        )
        .child(
            div().flex().gap(z(6.)).items_center()
                .child(
                    div()
                        .id("dcp-scl-start")
                        .flex_1()
                        .py(z(7.))
                        .rounded(z(8.))
                        .bg(if running { gpui::rgba(0x5865f244) } else { gpui::rgb(0x5865f2) })
                        .cursor_pointer()
                        .text_center()
                        .text_size(z(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0xffffff))
                        .child(if running { format!("Cloning... {progress}%") } else { "Start Cloning".into() })
                        .on_click(move |_, _, cx| {
                            e_start.update(cx, |a, cx| start_clone(a, cx));
                        }),
                )
                .when(running, |d| {
                    d.child(
                        div()
                            .id("dcp-scl-stop")
                            .px(z(10.))
                            .py(z(7.))
                            .rounded(z(8.))
                            .bg(gpui::rgb(0xda373c))
                            .cursor_pointer()
                            .text_size(z(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(gpui::rgb(0xffffff))
                            .child("Stop")
                            .on_click(move |_, _, cx| {
                                STATE.with(|s| s.borrow().cancel_flag.store(true, Ordering::Relaxed));
                                push_log("Cancellation requested...", LogKind::Warn);
                                e_stop.update(cx, |_, cx| cx.notify());
                            }),
                    )
                })
                .child(
                    div()
                        .id("dcp-scl-bp")
                        .px(z(9.))
                        .py(z(7.))
                        .rounded(z(8.))
                        .bg(gpui::rgba(0xffffff14))
                        .cursor_pointer()
                        .text_size(z(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(gpui::rgb(0xf5f2ff))
                        .child("Blueprint")
                        .on_click(move |_, _, cx| {
                            if let Some(gid) = snapshot_gid {
                                let dir = phoenix_darkcord::darkcord_data_dir().join("server-clones");
                                let _ = std::fs::create_dir_all(&dir);
                                let out = dir.join(format!("{}.json", gid.0));
                                let ok = std::fs::write(&out, &snapshot_json).is_ok();
                                e_save.update(cx, |a, cx| {
                                    a.parity_toast(if ok { format!("Saved server-clones/{}.json", gid.0) } else { "Failed to save blueprint.".into() }, cx);
                                });
                            }
                        }),
                ),
        );

    if running {
        body = body.child(
            div().h(z(5.)).w_full().rounded(z(3.)).bg(gpui::rgba(0xffffff18)).overflow_hidden().child(
                div().h_full().w(gpui::relative(progress as f32 / 100.0)).bg(gpui::rgb(0x5865f2)),
            ),
        );
    }

    if !logs.is_empty() {
        let mut log_box = div()
            .id("dcp-scl-logs")
            .max_h(z(140.))
            .overflow_y_scroll()
            .p(z(6.))
            .rounded(z(6.))
            .bg(gpui::rgba(0x00000055))
            .flex()
            .flex_col()
            .gap(z(2.));
        for entry in logs {
            let color = match entry.kind {
                LogKind::Ok => gpui::rgb(0x4ade80),
                LogKind::Err => gpui::rgb(0xf87171),
                LogKind::Warn => gpui::rgb(0xfbbf24),
                LogKind::Info => gpui::rgb(0xc4b5fd),
            };
            log_box = log_box.child(div().text_size(z(10.)).text_color(color).child(entry.text));
        }
        body = body.child(log_box);
    }

    super::darkcord_popouts::shell_card("dcp-scl", "Server Cloner", None, 400., e_cl, body)
}
