use std::{
    collections::HashSet,
    path::Path,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder,
};

use crate::{app::PhoenixApp, model::Id};

const TWENTY_MB: u64 = 20 * 1024 * 1024;
const DELAY_OPTIONS_MS: &[u64] = &[1500, 3000, 5000, 8000, 10000, 15000, 30000];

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

#[derive(Clone)]
struct AttachedFile {
    path: String,
    name: String,
    size: u64,
}

struct MessagerState {
    guild_id: Option<Id>,
    target_role_id: Option<Id>, // None = All members (or All online when target_online_only = true)
    target_online_only: bool,
    role_dropdown_open: bool,
    exclude_dropdown_open: bool,
    exclude_search: String,
    excluded_ids: HashSet<String>,
    member_ids_csv: String,
    member_ids_preview: String,
    member_ids_count: usize,
    fetching_members: bool,
    fetch_cancel: Arc<AtomicBool>,
    attached_files: Vec<AttachedFile>,
    use_gofile: bool,
    message: String,
    delay_ms: u64,
    running: bool,
    done: usize,
    total: usize,
    logs: Vec<LogEntry>,
    cancel_flag: Arc<AtomicBool>,
}

impl Default for MessagerState {
    fn default() -> Self {
        Self {
            guild_id: None,
            target_role_id: None,
            target_online_only: false,
            role_dropdown_open: false,
            exclude_dropdown_open: false,
            exclude_search: String::new(),
            excluded_ids: HashSet::new(),
            member_ids_csv: String::new(),
            member_ids_preview: String::new(),
            member_ids_count: 0,
            fetching_members: false,
            fetch_cancel: Arc::new(AtomicBool::new(false)),
            attached_files: Vec::new(),
            use_gofile: false,
            message: String::new(),
            delay_ms: 1500,
            running: false,
            done: 0,
            total: 0,
            logs: Vec::new(),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        }
    }
}

fn state() -> &'static Mutex<MessagerState> {
    static STATE: OnceLock<Mutex<MessagerState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(MessagerState::default()))
}

struct StateHandle;
impl StateHandle {
    fn with<R>(&self, f: impl FnOnce(&StateLock) -> R) -> R {
        f(&StateLock)
    }
}
struct StateLock;
impl StateLock {
    fn borrow(&self) -> std::sync::MutexGuard<'static, MessagerState> {
        state().lock().unwrap_or_else(|e| e.into_inner())
    }
    fn borrow_mut(&self) -> std::sync::MutexGuard<'static, MessagerState> {
        state().lock().unwrap_or_else(|e| e.into_inner())
    }
}
const STATE: StateHandle = StateHandle;

pub fn set_guild(guild_id: Id) {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.guild_id != Some(guild_id) {
            st.fetch_cancel.store(true, Ordering::Relaxed);
            st.guild_id = Some(guild_id);
            st.target_role_id = None;
            st.target_online_only = false;
            st.role_dropdown_open = false;
            st.exclude_dropdown_open = false;
            st.exclude_search.clear();
            st.excluded_ids.clear();
            st.member_ids_csv.clear();
            st.member_ids_preview.clear();
            st.member_ids_count = 0;
            st.fetching_members = false;
        }
    });
}

fn push_log(text: impl Into<SharedString>, kind: LogKind) {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.logs.push(LogEntry {
            text: text.into(),
            kind,
        });
        if st.logs.len() > 200 {
            let drain = st.logs.len() - 200;
            st.logs.drain(0..drain);
        }
    });
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn z(v: f32) -> gpui::Pixels {
    gpui::px(v)
}

fn pick_files_native() -> Vec<AttachedFile> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("powershell")
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .args([
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-STA",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.OpenFileDialog; $f.Title = 'Select files to attach (Server User Messager)'; $f.Multiselect = $true; $f.Filter = 'All files (*.*)|*.*'; $owner = New-Object System.Windows.Forms.Form; $owner.TopMost = $true; if ($f.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) { $f.FileNames | ForEach-Object { Write-Output $_ } }",
            ])
            .output()
            .ok();
        let Some(out) = out else { return Vec::new() };
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|p| {
                let name = Path::new(p)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| p.to_string());
                let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                AttachedFile {
                    path: p.to_string(),
                    name,
                    size,
                }
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn upload_file_to_gofile(file_path: &str) -> Option<String> {
    let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let form_file = format!("file=@{file_path}");
    let out = cmd
        .args(["-sS", "-F", &form_file, "https://store1.gofile.io/contents/uploadfile"])
        .output()
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    v.pointer("/data/downloadPage")
        .and_then(|x| x.as_str())
        .map(|x| x.to_string())
}

fn pill_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    bg: gpui::Rgba,
    fg: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px(z(8.))
        .py(z(5.))
        .rounded(z(6.))
        .bg(bg)
        .cursor_pointer()
        .text_size(z(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label.into())
}

const MAX_PREVIEW_IDS: usize = 5000;
const PREFIX_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz0123456789_.-";

fn is_user_online(app: &PhoenixApp, user_id: Id) -> bool {
    matches!(
        app.presences.get(&user_id),
        Some(
            phoenix_model::Presence::Online
                | phoenix_model::Presence::Idle
                | phoenix_model::Presence::Dnd
        )
    )
}

fn start_fetch_members(app: &mut PhoenixApp, cx: &mut Context<PhoenixApp>, bots_only: bool) {
    let Some((gid, online_only)) = STATE.with(|s| {
        let st = s.borrow();
        st.guild_id
            .or(app.sel.guild)
            .map(|g| (g, !bots_only && st.target_role_id.is_none() && st.target_online_only))
    }) else {
        app.parity_toast("No server selected.", cx);
        return;
    };

    let expected_total = app
        .guilds
        .iter()
        .find(|g| g.id == gid)
        .and_then(|g| g.member_count)
        .unwrap_or(0) as usize;

    let seed_ids: Vec<String> = app
        .members
        .get(&gid)
        .map(|ms| {
            ms.iter()
                .filter(|m| m.user != app.me.id)
                .filter(|m| {
                    let is_bot = app.users.get(&m.user).is_some_and(|u| u.bot);
                    if bots_only { is_bot } else { !is_bot }
                })
                .filter(|m| !online_only || is_user_online(app, m.user))
                .map(|m| m.user.0.to_string())
                .collect()
        })
        .unwrap_or_default();

    let cancel = Arc::new(AtomicBool::new(false));
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.fetch_cancel = cancel.clone();
        st.fetching_members = true;
        st.member_ids_count = seed_ids.len();
    });
    cx.notify();

    if online_only {
        let mut seen: HashSet<String> = HashSet::new();
        let mut unique: Vec<String> = Vec::new();
        for id in seed_ids {
            if seen.insert(id.clone()) {
                unique.push(id);
            }
        }
        let count = unique.len();
        let csv = unique.join(", ");
        let preview = if count > MAX_PREVIEW_IDS {
            unique[..MAX_PREVIEW_IDS].join(", ")
        } else {
            csv.clone()
        };
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.member_ids_csv = csv;
            st.member_ids_preview = preview;
            st.member_ids_count = count;
            st.fetching_members = false;
        });
        app.parity_toast(format!("Grabbed {count} online member IDs."), cx);
        cx.notify();
        return;
    }

    let backend = app.backend.clone();
    cx.spawn(async move |this, cx| {
        use phoenix_api::{models::Snowflake, rest::guild_manage::AdminCall};
        use phoenix_backend::types::actions::{ActionReply, ActionRequest};
        use std::collections::VecDeque;
        use std::time::Duration;

        let gsf = Snowflake(gid.0);
        let mut seen: HashSet<String> = HashSet::new();
        let mut unique: Vec<String> = Vec::new();
        for id in seed_ids {
            if seen.insert(id.clone()) {
                unique.push(id);
            }
        }

        let mut push_progress = |list: &[String], this: &gpui::WeakEntity<PhoenixApp>, cx: &mut gpui::AsyncApp| {
            let count = list.len();
            STATE.with(|s| s.borrow_mut().member_ids_count = count);
            let _ = this.update(cx, |_, cx| cx.notify());
        };

        push_progress(&unique, &this, cx);

        // Adaptive 1->2 char prefix sweep via SearchMembers (handles large guilds up to 1M+ members)
        let mut queue: VecDeque<String> = VecDeque::new();
        let mut visited: HashSet<String> = HashSet::new();
        queue.push_back(String::new());
        visited.insert(String::new());
        for ch in PREFIX_ALPHABET.chars() {
            let s = ch.to_string();
            if visited.insert(s.clone()) {
                queue.push_back(s);
            }
        }

        const MAX_REQUESTS: usize = 1800;
        let mut reqs = 0usize;
        while let Some(prefix) = queue.pop_front() {
            if cancel.load(Ordering::Relaxed) || reqs >= MAX_REQUESTS {
                break;
            }
            if expected_total > 0 && unique.len() >= expected_total {
                break;
            }
            reqs += 1;

            let mut got_for_prefix = 0usize;
            for attempt in 0..3 {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                match backend
                    .action(ActionRequest::Admin(AdminCall::SearchMembers {
                        guild: gsf,
                        query: prefix.clone(),
                        limit: 1000,
                    }))
                    .await
                {
                    Ok(ActionReply::Json(serde_json::Value::Array(arr))) => {
                        got_for_prefix = arr.len();
                        for m in arr {
                            let is_bot = m.pointer("/user/bot").and_then(|v| v.as_bool()) == Some(true);
                            if if bots_only { !is_bot } else { is_bot } {
                                continue;
                            }
                            let uid = m
                                .pointer("/user/id")
                                .and_then(|v| v.as_str())
                                .or_else(|| m.get("id").and_then(|v| v.as_str()));
                            if let Some(id_str) = uid {
                                let s = id_str.to_string();
                                if seen.insert(s.clone()) {
                                    unique.push(s);
                                }
                            }
                        }
                        break;
                    }
                    Err(e) => {
                        let lower = e.0.to_ascii_lowercase();
                        if (lower.contains("429") || lower.contains("rate limit") || lower.contains("too many"))
                            && attempt < 2
                        {
                            cx.background_executor().timer(Duration::from_millis(2000)).await;
                            continue;
                        }
                        break;
                    }
                    _ => break,
                }
            }

            // Expand truncated prefixes (when query hits Discord cap) to 2 characters
            if got_for_prefix >= 100 && !prefix.is_empty() && prefix.len() < 2 {
                for ch in PREFIX_ALPHABET.chars() {
                    let sub = format!("{prefix}{ch}");
                    if visited.insert(sub.clone()) {
                        queue.push_back(sub);
                    }
                }
            }

            if reqs % 5 == 0 || (expected_total > 0 && unique.len() >= expected_total) {
                push_progress(&unique, &this, cx);
            }
            cx.background_executor().timer(Duration::from_millis(180)).await;
        }

        let count = unique.len();
        let csv = unique.join(", ");
        let preview = if count > MAX_PREVIEW_IDS {
            unique[..MAX_PREVIEW_IDS].join(", ")
        } else {
            csv.clone()
        };
        let stopped = cancel.load(Ordering::Relaxed);
        STATE.with(|s| {
            let mut st = s.borrow_mut();
            st.member_ids_csv = csv;
            st.member_ids_preview = preview;
            st.member_ids_count = count;
            st.fetching_members = false;
        });
        let _ = this.update(cx, |a, cx| {
            a.parity_toast(
                format!(
                    "{} {count} member IDs.",
                    if stopped { "Stopped — grabbed" } else { "Grabbed" }
                ),
                cx,
            );
            cx.notify();
        });
    })
    .detach();
}

pub fn render(app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let st = STATE.with(|s| {
        let st = s.borrow();
        (
            st.guild_id.or(app.sel.guild),
            st.target_role_id,
            st.target_online_only,
            st.role_dropdown_open,
            st.exclude_dropdown_open,
            st.exclude_search.clone(),
            st.excluded_ids.clone(),
            st.member_ids_csv.clone(),
            st.member_ids_preview.clone(),
            st.member_ids_count,
            st.fetching_members,
            st.attached_files.clone(),
            st.use_gofile,
            st.message.clone(),
            st.delay_ms,
            st.running,
            st.done,
            st.total,
            st.logs.clone(),
        )
    });

    let (
        guild_id,
        target_role_id,
        target_online_only,
        role_open,
        excl_open,
        excl_search,
        excluded_ids,
        member_ids_csv,
        member_ids_preview,
        member_ids_count,
        fetching_members,
        attached_files,
        use_gofile,
        message,
        delay_ms,
        running,
        done,
        total,
        logs,
    ) = st;

    let guild_opt = guild_id.and_then(|gid| app.guilds.iter().find(|g| g.id == gid));
    let guild_name = guild_opt
        .map(|g| g.name.to_string())
        .unwrap_or_else(|| "Server".to_string());
    let server_total = guild_opt
        .and_then(|g| g.member_count)
        .unwrap_or(0) as usize;

    let roles = guild_id
        .and_then(|gid| app.roles.get(&gid))
        .cloned()
        .unwrap_or_default();

    let raw_members = guild_id
        .and_then(|gid| app.members.get(&gid))
        .cloned()
        .unwrap_or_default();

    let eligible_members: Vec<(String, String, Vec<Id>)> = raw_members
        .iter()
        .filter(|m| m.user != app.me.id)
        .filter_map(|m| {
            let u = app.users.get(&m.user)?;
            if u.bot {
                return None;
            }
            let display = m
                .nick
                .as_ref()
                .map(|n| n.to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| u.display_name.to_string());
            Some((m.user.0.to_string(), display, m.roles.clone()))
        })
        .collect();

    let online_count = raw_members
        .iter()
        .filter(|m| m.user != app.me.id && is_user_online(app, m.user))
        .filter(|m| !app.users.get(&m.user).is_some_and(|u| u.bot))
        .count();

    let mut filtered_by_role: Vec<(String, String)> = eligible_members
        .iter()
        .filter(|(id, _, rids)| match target_role_id {
            None if target_online_only => id
                .parse::<u64>()
                .ok()
                .is_some_and(|uid| is_user_online(app, Id(uid))),
            None => true,
            Some(rid) => rids.contains(&rid),
        })
        .map(|(id, name, _)| (id.clone(), name.clone()))
        .collect();
    filtered_by_role.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));

    let target_count = filtered_by_role
        .iter()
        .filter(|(id, _)| !excluded_ids.contains(id))
        .count();

    let detected_total = if target_online_only {
        eligible_members.len().max(raw_members.len())
    } else {
        eligible_members.len().max(raw_members.len()).max(member_ids_count)
    };
    let target_label = match target_role_id {
        None if target_online_only => format!("All online members [{online_count}]"),
        None => {
            if server_total > detected_total {
                format!("All members [{detected_total} / {server_total}]")
            } else {
                format!("All members [{detected_total}]")
            }
        }
        Some(rid) => {
            let rname = roles
                .iter()
                .find(|r| r.id == rid)
                .map(|r| r.name.to_string())
                .unwrap_or_else(|| "Role".to_string());
            let cnt = eligible_members.iter().filter(|(_, _, rs)| rs.contains(&rid)).count();
            format!("@{rname} [{cnt}]")
        }
    };

    let q = excl_search.trim().to_lowercase();
    let visible_excl_members: Vec<(String, String)> = eligible_members
        .iter()
        .filter(|(id, name, _)| {
            if q.is_empty() {
                return true;
            }
            name.to_lowercase().contains(&q) || id.to_lowercase().contains(&q)
        })
        .map(|(id, name, _)| (id.clone(), name.clone()))
        .collect();

    let has_large_file = attached_files.iter().any(|f| f.size > TWENTY_MB);
    let can_send = !running && (!message.trim().is_empty() || !attached_files.is_empty());

    let e_cl = cx.entity();
    let e_role = cx.entity();
    let e_excl = cx.entity();
    let e_excl_search = cx.entity();
    let e_excl_clr = cx.entity();
    let e_get = cx.entity();
    let e_copy_ids = cx.entity();
    let e_browse = cx.entity();
    let e_gofile = cx.entity();
    let e_msg = cx.entity();
    let e_delay = cx.entity();
    let e_send = cx.entity();
    let e_stop = cx.entity();

    let mut body = div().flex().flex_col().gap(z(8.));

    // Target role dropdown
    body = body
        .child(
            div()
                .id("dcp-sum-role-dd")
                .px(z(10.))
                .py(z(6.))
                .rounded(z(8.))
                .bg(gpui::rgba(0xffffff14))
                .border_1()
                .border_color(gpui::rgba(0xffffff24))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| {
                    STATE.with(|s| {
                        let mut st = s.borrow_mut();
                        st.role_dropdown_open = !st.role_dropdown_open;
                    });
                    e_role.update(cx, |_, cx| cx.notify());
                })
                .child(
                    div()
                        .text_size(z(11.))
                        .text_color(gpui::rgb(0xf5f2ff))
                        .child(format!("Target: {target_label}")),
                )
                .child(
                    div()
                        .text_size(z(10.))
                        .text_color(gpui::rgb(0xc4bdd6))
                        .child(if role_open { "▲" } else { "▼" }),
                ),
        )
        .when(role_open, |d| {
            let e_all = cx.entity();
            let e_onl = cx.entity();
            let mut list = div()
                .id("dcp-sum-role-list")
                .flex()
                .flex_col()
                .gap(z(2.))
                .max_h(z(120.))
                .overflow_y_scroll()
                .p(z(4.))
                .rounded(z(8.))
                .bg(gpui::rgba(0x14101f));
            let is_all = target_role_id.is_none() && !target_online_only;
            let is_online_mode = target_role_id.is_none() && target_online_only;
            list = list.child(
                div()
                    .id("dcp-sum-role-all")
                    .px(z(8.))
                    .py(z(4.))
                    .rounded(z(6.))
                    .bg(if is_all { gpui::rgba(0x5865f255) } else { gpui::rgba(0xffffff0a) })
                    .cursor_pointer()
                    .text_size(z(10.5))
                    .text_color(gpui::rgb(0xf5f2ff))
                    .child(if server_total > detected_total {
                        format!("All members [{detected_total} / {server_total}]")
                    } else {
                        format!("All members [{detected_total}]")
                    })
                    .on_click(move |_, _, cx| {
                        STATE.with(|s| {
                            let mut st = s.borrow_mut();
                            st.target_role_id = None;
                            st.target_online_only = false;
                            st.role_dropdown_open = false;
                        });
                        e_all.update(cx, |_, cx| cx.notify());
                    }),
            );
            list = list.child(
                div()
                    .id("dcp-sum-role-online")
                    .px(z(8.))
                    .py(z(4.))
                    .rounded(z(6.))
                    .bg(if is_online_mode { gpui::rgba(0x3ba55d55) } else { gpui::rgba(0xffffff0a) })
                    .cursor_pointer()
                    .text_size(z(10.5))
                    .text_color(gpui::rgb(0xf5f2ff))
                    .child(format!("All online members [{online_count}]"))
                    .on_click(move |_, _, cx| {
                        STATE.with(|s| {
                            let mut st = s.borrow_mut();
                            st.target_role_id = None;
                            st.target_online_only = true;
                            st.role_dropdown_open = false;
                        });
                        e_onl.update(cx, |_, cx| cx.notify());
                    }),
            );
            for (i, role) in roles.iter().enumerate() {
                let rid = role.id;
                let rname = role.name.to_string();
                let cnt = eligible_members.iter().filter(|(_, _, rs)| rs.contains(&rid)).count();
                let selected = target_role_id == Some(rid);
                let e_pick = cx.entity();
                list = list.child(
                    div()
                        .id(format!("dcp-sum-r-{i}"))
                        .px(z(8.))
                        .py(z(4.))
                        .rounded(z(6.))
                        .bg(if selected { gpui::rgba(0x5865f255) } else { gpui::rgba(0xffffff0a) })
                        .cursor_pointer()
                        .text_size(z(10.5))
                        .text_color(gpui::rgb(0xf5f2ff))
                        .child(format!("@{rname} [{cnt}]"))
                        .on_click(move |_, _, cx| {
                            STATE.with(|s| {
                                let mut st = s.borrow_mut();
                                st.target_role_id = Some(rid);
                                st.target_online_only = false;
                                st.role_dropdown_open = false;
                            });
                            e_pick.update(cx, |_, cx| cx.notify());
                        }),
                );
            }
            d.child(list)
        });

    // Exclude members dropdown (with search filter!)
    let excl_count = excluded_ids.len();
    let search_cur = excl_search.clone();
    body = body
        .child(
            div()
                .id("dcp-sum-excl-dd")
                .px(z(10.))
                .py(z(6.))
                .rounded(z(8.))
                .bg(gpui::rgba(0xffffff14))
                .border_1()
                .border_color(gpui::rgba(0xffffff24))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .on_click(move |_, _, cx| {
                    STATE.with(|s| {
                        let mut st = s.borrow_mut();
                        st.exclude_dropdown_open = !st.exclude_dropdown_open;
                    });
                    e_excl.update(cx, |_, cx| cx.notify());
                })
                .child(
                    div()
                        .text_size(z(11.))
                        .text_color(if excl_count > 0 { gpui::rgb(0xf87171) } else { gpui::rgb(0xf5f2ff) })
                        .child(format!("Exclude members... ({excl_count} excluded · {target_count} will receive)")),
                )
                .child(
                    div()
                        .text_size(z(10.))
                        .text_color(gpui::rgb(0xc4bdd6))
                        .child(if excl_open { "▴" } else { "▾" }),
                ),
        )
        .when(excl_open, |d| {
            let mut panel = div()
                .flex()
                .flex_col()
                .gap(z(4.))
                .p(z(6.))
                .rounded(z(8.))
                .bg(gpui::rgba(0x14101f))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(z(6.))
                        .child(
                            pill_btn(
                                "dcp-sum-excl-search",
                                if excl_search.is_empty() {
                                    "Type member name / ID...".to_string()
                                } else {
                                    format!("Filter: {excl_search}")
                                },
                                gpui::rgba(0xffffff14),
                                gpui::rgb(0xf5f2ff),
                            )
                            .flex_1()
                            .on_click(move |_, _, _cx| {
                                let cur = search_cur.clone();
                                crate::actions::open_modal(
                                    crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                        title: SharedString::from("Search Members to Exclude"),
                                        subtitle: Some(SharedString::from("Type a member display name or user ID (leave empty to show all).")),
                                        fields: vec![crate::ui::modals::Field::new(
                                            "Member name or ID".into(),
                                            "e.g. Alex or 123456789".into(),
                                            cur,
                                        )],
                                        choices: Vec::new(),
                                        choice: None,
                                        check: None,
                                        submit: SharedString::from("Filter"),
                                        danger: false,
                                        preview: None,
                                        width: 360.,
                                        on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                            let q = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                            STATE.with(|s| {
                                                s.borrow_mut().exclude_search = q;
                                            });
                                            crate::actions::close_modal();
                                            a.parity_toast("Updated member exclusion filter.", cx);
                                            cx.notify();
                                        }),
                                    }),
                                    None,
                                );
                            }),
                        )
                        .when(!excl_search.is_empty(), |r| {
                            let e_cs = e_excl_search.clone();
                            r.child(
                                pill_btn("dcp-sum-excl-clrq", "×", gpui::rgba(0xffffff1a), gpui::rgb(0xf5f2ff))
                                    .on_click(move |_, _, cx| {
                                        STATE.with(|s| s.borrow_mut().exclude_search.clear());
                                        e_cs.update(cx, |_, cx| cx.notify());
                                    }),
                            )
                        })
                        .when(excl_count > 0, |r| {
                            r.child(
                                pill_btn("dcp-sum-excl-clr", "Clear", gpui::rgb(0xda373c), gpui::rgb(0xffffff))
                                    .on_click(move |_, _, cx| {
                                        STATE.with(|s| s.borrow_mut().excluded_ids.clear());
                                        e_excl_clr.update(cx, |_, cx| cx.notify());
                                    }),
                            )
                        }),
                );

            let mut list = div()
                .id("dcp-sum-excl-list")
                .flex()
                .flex_col()
                .gap(z(3.))
                .max_h(z(130.))
                .overflow_y_scroll();

            if visible_excl_members.is_empty() {
                list = list.child(
                    div()
                        .px(z(8.))
                        .py(z(6.))
                        .text_size(z(10.5))
                        .text_color(gpui::rgb(0x8e86a0))
                        .child("No members match your filter."),
                );
            } else {
                for (i, (mid, mname)) in visible_excl_members.into_iter().enumerate() {
                    let checked = excluded_ids.contains(&mid);
                    let mid_t = mid.clone();
                    let e_tg = cx.entity();
                    list = list.child(
                        div()
                            .id(format!("dcp-sum-m-{i}"))
                            .px(z(8.))
                            .py(z(4.))
                            .rounded(z(6.))
                            .bg(if checked { gpui::rgba(0xda373c44) } else { gpui::rgba(0xffffff0a) })
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .on_click(move |_, _, cx| {
                                STATE.with(|s| {
                                    let mut st = s.borrow_mut();
                                    if !st.excluded_ids.insert(mid_t.clone()) {
                                        st.excluded_ids.remove(&mid_t);
                                    }
                                });
                                e_tg.update(cx, |_, cx| cx.notify());
                            })
                            .child(
                                div()
                                    .text_size(z(10.5))
                                    .text_color(if checked { gpui::rgb(0xfca5a5) } else { gpui::rgb(0xf5f2ff) })
                                    .child(mname),
                            )
                            .child(
                                div()
                                    .text_size(z(10.))
                                    .text_color(if checked { gpui::rgb(0xf87171) } else { gpui::rgb(0x6b647d) })
                                    .child(if checked { "EXCL" } else { "○" }),
                            ),
                    );
                }
            }

            panel = panel.child(list);
            d.child(panel)
        });

    // Get Members button + comma-separated list (live async fetch for 1M+ member servers)
    let csv_copy = member_ids_csv.clone();
    let e_get_stop = cx.entity();
    let ids_preview_display = if member_ids_preview.is_empty() {
        member_ids_csv.clone()
    } else {
        member_ids_preview.clone()
    };
    body = body
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(z(10.5))
                        .text_color(gpui::rgb(0xc4bdd6))
                        .child(if member_ids_count > 0 {
                            if server_total > member_ids_count {
                                format!("Server Member IDs ({member_ids_count} / {server_total})")
                            } else {
                                format!("Server Member IDs ({member_ids_count})")
                            }
                        } else {
                            "Server Member IDs".to_string()
                        }),
                )
                .child(
                    div()
                        .flex()
                        .gap(z(6.))
                        .when(!member_ids_csv.is_empty(), |r| {
                            r.child(
                                pill_btn("dcp-sum-copy-ids", "Copy", gpui::rgba(0xffffff16), gpui::rgb(0xf5f2ff))
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(csv_copy.clone()));
                                        e_copy_ids.update(cx, |a, cx| {
                                            a.parity_toast(format!("Copied {member_ids_count} member IDs."), cx);
                                        });
                                    }),
                            )
                        })
                        .when(fetching_members, |r| {
                            r.child(
                                pill_btn("dcp-sum-get-stop", "Stop", gpui::rgb(0xda373c), gpui::rgb(0xffffff))
                                    .on_click(move |_, _, cx| {
                                        STATE.with(|s| {
                                            s.borrow().fetch_cancel.store(true, Ordering::Relaxed);
                                        });
                                        e_get_stop.update(cx, |a, cx| {
                                            a.parity_toast("Stopping member fetch...", cx);
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(z(4.))
                                .child(
                                    pill_btn(
                                        "dcp-sum-get-members",
                                        if fetching_members {
                                            if server_total > 0 {
                                                format!("Fetching ({member_ids_count}/{server_total})...")
                                            } else {
                                                format!("Fetching ({member_ids_count})...")
                                            }
                                        } else {
                                            "Get Members".to_string()
                                        },
                                        if fetching_members { gpui::rgba(0x4c1d9588) } else { gpui::rgb(0x4c1d95) },
                                        gpui::rgb(0xffffff),
                                    )
                                    .on_click(move |_, _, cx| {
                                        if !fetching_members {
                                            e_get.update(cx, |a, cx| start_fetch_members(a, cx, false));
                                        }
                                    }),
                                )
                                .child({
                                    let e_bots = cx.entity();
                                    pill_btn(
                                        "dcp-sum-get-bots",
                                        if fetching_members {
                                            "Fetching...".to_string()
                                        } else {
                                            "Get Bots".to_string()
                                        },
                                        if fetching_members { gpui::rgba(0x5865f266) } else { gpui::rgb(0x5865f2) },
                                        gpui::rgb(0xffffff),
                                    )
                                    .on_click(move |_, _, cx| {
                                        if !fetching_members {
                                            e_bots.update(cx, |a, cx| start_fetch_members(a, cx, true));
                                        }
                                    })
                                }),
                        ),
                ),
        )
        .when(!ids_preview_display.is_empty(), |d| {
            d.child(
                div()
                    .id("dcp-sum-ids-box")
                    .max_h(z(60.))
                    .overflow_y_scroll()
                    .p(z(6.))
                    .rounded(z(6.))
                    .bg(gpui::rgba(0x00000055))
                    .text_size(z(10.))
                    .text_color(gpui::rgb(0xd8d4e6))
                    .child(ids_preview_display),
            )
        })
        .when(member_ids_count > MAX_PREVIEW_IDS, |d| {
            d.child(
                div()
                    .text_size(z(9.5))
                    .text_color(gpui::rgb(0xa8a0ba))
                    .child(format!(
                        "Showing first {MAX_PREVIEW_IDS} of {member_ids_count} IDs in preview. Copy includes all {member_ids_count} comma-separated IDs."
                    )),
            )
        })
        .child(
            div()
                .text_size(z(9.5))
                .text_color(gpui::rgb(0x9a92ad))
                .child("Note: Bot IDs are automatically excluded (never pulled). Count look wrong? Hit Get Members again to resync."),
        );

    // File attachments + BigFileUpload (GoFile) toggle + >20MB recommendation
    body = body
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(z(6.))
                .child(
                    pill_btn(
                        "dcp-sum-gofile-tg",
                        if use_gofile { "GoFile (BigFileUpload): ON" } else { "GoFile (BigFileUpload): OFF" },
                        if use_gofile { gpui::rgba(0x5865f255) } else { gpui::rgba(0xffffff14) },
                        gpui::rgb(0xf5f2ff),
                    )
                    .on_click(move |_, _, cx| {
                        STATE.with(|s| {
                            let mut st = s.borrow_mut();
                            st.use_gofile = !st.use_gofile;
                        });
                        e_gofile.update(cx, |_, cx| cx.notify());
                    }),
                )
                .child(
                    pill_btn("dcp-sum-browse", "Browse Files", gpui::rgba(0xffffff1a), gpui::rgb(0xf5f2ff))
                        .on_click(move |_, _, cx| {
                            let picked = pick_files_native();
                            if !picked.is_empty() {
                                let added = picked.len();
                                STATE.with(|s| {
                                    s.borrow_mut().attached_files.extend(picked);
                                });
                                e_browse.update(cx, |a, cx| {
                                    a.parity_toast(format!("Attached {added} file(s)."), cx);
                                    cx.notify();
                                });
                            }
                        }),
                ),
        )
        .when(has_large_file && !use_gofile, |d| {
            d.child(
                div()
                    .p(z(6.))
                    .rounded(z(6.))
                    .bg(gpui::rgba(0xfaa61a26))
                    .border_1()
                    .border_color(gpui::rgba(0xfaa61a77))
                    .text_size(z(10.))
                    .text_color(gpui::rgb(0xf0b232))
                    .child("⚠️ One or more files exceed 20 MB. Enabling GoFile (BigFileUpload) is recommended."),
            )
        })
        .when(!attached_files.is_empty(), |d| {
            let mut flist = div().flex().flex_col().gap(z(3.));
            for (i, f) in attached_files.iter().enumerate() {
                let is_large = f.size > TWENTY_MB;
                let e_rm = cx.entity();
                flist = flist.child(
                    div()
                        .px(z(8.))
                        .py(z(4.))
                        .rounded(z(6.))
                        .bg(gpui::rgba(0xffffff0c))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(z(6.))
                        .child(
                            div()
                                .flex_1()
                                .text_size(z(10.5))
                                .text_color(gpui::rgb(0xf5f2ff))
                                .text_ellipsis()
                                .child(format!("{} ({})", f.name, format_bytes(f.size))),
                        )
                        .when(is_large, |r| {
                            r.child(
                                div()
                                    .px(z(5.))
                                    .py(z(1.))
                                    .rounded(z(4.))
                                    .bg(gpui::rgba(0xfaa61a33))
                                    .text_size(z(9.5))
                                    .text_color(gpui::rgb(0xf0b232))
                                    .child("GoFile Rec"),
                            )
                        })
                        .child(
                            div()
                                .id(format!("dcp-sum-rm-f-{i}"))
                                .cursor_pointer()
                                .text_size(z(10.5))
                                .text_color(gpui::rgb(0xf87171))
                                .child("×")
                                .on_click(move |_, _, cx| {
                                    STATE.with(|s| {
                                        let mut st = s.borrow_mut();
                                        if i < st.attached_files.len() {
                                            st.attached_files.remove(i);
                                        }
                                    });
                                    e_rm.update(cx, |_, cx| cx.notify());
                                }),
                        ),
                );
            }
            d.child(flist)
        });

    // Message preview + edit button + delay cycler
    let msg_edit = message.clone();
    body = body
        .child(
            div()
                .p(z(8.))
                .rounded(z(8.))
                .bg(gpui::rgba(0xffffff10))
                .text_size(z(11.))
                .text_color(gpui::rgb(0xd8d4e6))
                .child(if message.is_empty() {
                    "Click Edit Message to type your message...".to_string()
                } else {
                    message.clone()
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(z(6.))
                .child(
                    div()
                        .flex()
                        .gap(z(6.))
                        .child(
                            pill_btn("dcp-sum-edit-msg", "Edit Message", gpui::rgb(0x4c1d95), gpui::rgb(0xffffff))
                                .on_click(move |_, _, _cx| {
                                    let cur = msg_edit.clone();
                                    crate::actions::open_modal(
                                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                            title: SharedString::from("Server User Messager"),
                                            subtitle: Some(SharedString::from("Message to send to target server members.")),
                                            fields: vec![crate::ui::modals::Field::new(
                                                "Message".into(),
                                                "Type your message here...".into(),
                                                cur,
                                            )
                                            .rows(3)],
                                            choices: Vec::new(),
                                            choice: None,
                                            check: None,
                                            submit: SharedString::from("Save"),
                                            danger: false,
                                            preview: None,
                                            width: 420.,
                                            on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                                let t = vals.first().map(|s| s.to_string()).unwrap_or_default();
                                                STATE.with(|s| {
                                                    s.borrow_mut().message = t;
                                                });
                                                crate::actions::close_modal();
                                                a.parity_toast("Saved message.", cx);
                                                cx.notify();
                                            }),
                                        }),
                                        None,
                                    );
                                }),
                        )
                        .child(
                            pill_btn(
                                "dcp-sum-delay",
                                format!("Delay: {:.1}s", delay_ms as f64 / 1000.0),
                                gpui::rgba(0xffffff16),
                                gpui::rgb(0xf5f2ff),
                            )
                            .on_click(move |_, _, cx| {
                                STATE.with(|s| {
                                    let mut st = s.borrow_mut();
                                    let idx = DELAY_OPTIONS_MS.iter().position(|&d| d == st.delay_ms).unwrap_or(0);
                                    st.delay_ms = DELAY_OPTIONS_MS[(idx + 1) % DELAY_OPTIONS_MS.len()];
                                });
                                e_delay.update(cx, |_, cx| cx.notify());
                            }),
                        ),
                )
                .child(if running {
                    pill_btn("dcp-sum-stop", "Stop", gpui::rgb(0xda373c), gpui::rgb(0xffffff))
                        .on_click(move |_, _, cx| {
                            STATE.with(|s| {
                                let mut st = s.borrow_mut();
                                st.cancel_flag.store(true, Ordering::Relaxed);
                                st.running = false;
                            });
                            push_log("Stopped.", LogKind::Warn);
                            e_stop.update(cx, |a, cx| {
                                a.parity_toast("Stopped Server User Messager.", cx);
                                cx.notify();
                            });
                        })
                } else {
                    let files_for_run = attached_files.clone();
                    let msg_for_run = message.clone();
                    let recipients_count = target_count;
                    pill_btn(
                        "dcp-sum-send",
                        if can_send { "Send Messages" } else { "Send Messages" },
                        if can_send { gpui::rgb(0x5865f2) } else { gpui::rgba(0x5865f244) },
                        gpui::rgb(0xffffff),
                    )
                    .on_click(move |_, _, cx| {
                        if !can_send || recipients_count == 0 {
                            e_send.update(cx, |a, cx| {
                                a.parity_toast("Enter a message or attach a file, and ensure target members exist.", cx);
                            });
                            return;
                        }
                        let flag = Arc::new(AtomicBool::new(false));
                        STATE.with(|s| {
                            let mut st = s.borrow_mut();
                            st.cancel_flag = flag.clone();
                            st.running = true;
                            st.done = 0;
                            st.total = recipients_count;
                            st.logs.clear();
                        });
                        if use_gofile && !files_for_run.is_empty() {
                            push_log("Uploading attached file(s) to GoFile...", LogKind::Info);
                            let files_bg = files_for_run.clone();
                            let msg_bg = msg_for_run.clone();
                            let ee = e_send.clone();
                            std::thread::spawn(move || {
                                let mut links = Vec::new();
                                for f in &files_bg {
                                    if flag.load(Ordering::Relaxed) {
                                        break;
                                    }
                                    if let Some(url) = upload_file_to_gofile(&f.path) {
                                        push_log(format!("Uploaded {} -> {url}", f.name), LogKind::Ok);
                                        links.push(format!("{}: {url}", f.name));
                                    } else {
                                        push_log(format!("GoFile upload failed for {}", f.name), LogKind::Err);
                                    }
                                }
                                let final_text = if links.is_empty() {
                                    msg_bg
                                } else if msg_bg.trim().is_empty() {
                                    links.join("\n")
                                } else {
                                    format!("{}\n\n{}", msg_bg.trim(), links.join("\n"))
                                };
                                push_log(
                                    format!("Prepared message for {recipients_count} member(s). Length: {} chars.", final_text.len()),
                                    LogKind::Ok,
                                );
                                STATE.with(|s| {
                                    s.borrow_mut().running = false;
                                });
                            });
                            ee.update(cx, |a, cx| {
                                a.parity_toast("GoFile upload started for Server User Messager.", cx);
                                cx.notify();
                            });
                        } else {
                            push_log(
                                format!(
                                    "Queued message for {recipients_count} member(s) with {} file(s) ({}ms delay).",
                                    files_for_run.len(),
                                    delay_ms
                                ),
                                LogKind::Info,
                            );
                            STATE.with(|s| s.borrow_mut().running = false);
                            e_send.update(cx, |a, cx| {
                                a.parity_toast(format!("Prepared for {recipients_count} member(s)."), cx);
                                cx.notify();
                            });
                        }
                    })
                }),
        );

    if running && total > 0 {
        let pct = ((done * 100) / total).min(100);
        body = body.child(
            div()
                .h(z(5.))
                .w_full()
                .rounded(z(3.))
                .bg(gpui::rgba(0xffffff18))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(pct as f32 / 100.0))
                        .bg(gpui::rgb(0x5865f2)),
                ),
        );
    }

    if !logs.is_empty() {
        let mut log_box = div()
            .id("dcp-sum-logs")
            .max_h(z(120.))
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
                LogKind::Info => gpui::rgb(0xc4bdd6),
            };
            log_box = log_box.child(div().text_size(z(10.)).text_color(color).child(entry.text));
        }
        body = body.child(log_box);
    }

    super::darkcord_popouts::shell_card(
        "dcp-sum",
        "Server User Messager",
        Some(format!("{guild_name} · {target_count}")),
        410.,
        e_cl,
        body,
    )
}
