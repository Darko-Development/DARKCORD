pub use phoenix_home_ui::add_friend;
pub mod data;
mod home_host;
pub mod friends;
pub mod nitro;
pub mod requests;
pub mod ollama;
pub mod topic;

use phoenix_chat_ui::history::HistoryHost as _;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div};

use crate::{
    app::PhoenixApp,
    backend::BackendError,
    model::Id,
    ui::home::data::{HomeView, NavEvent, NavReply, NavRequest, Overlay},
};

pub fn main_pane(app: &mut PhoenixApp, window: &mut Window, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let page = page_content(app, window, cx);
    if crate::theme::frame_borders() {
        return div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .border_l_1()
            .border_color(crate::theme::c(crate::theme::tok(crate::theme::generated::idx::BORDER_SUBTLE)))
            .child(page)
            .into_any_element();
    }
    page
}

fn framed_top(page: AnyElement) -> AnyElement {
    div()
        .size_full()
        .min_w_0()
        .flex()
        .flex_col()
        .border_t(crate::theme::z(phoenix_ui_kit::viewport::hairline_css()))
        .border_color(crate::theme::c(crate::theme::tok(crate::theme::generated::idx::APP_FRAME_BORDER)))
        .child(page)
        .into_any_element()
}

fn page_content(app: &mut PhoenixApp, window: &mut Window, cx: &mut Context<PhoenixApp>) -> AnyElement {
    if let Some(call) = crate::ui::call_view::render(app, window, cx) {
        return call;
    }
    if crate::ui::discovery::current().is_some() {
        return framed_top(crate::ui::discovery::page(app, window, cx));
    }
    if let Some(page) = crate::ui::guide::render(app, cx) {
        return page;
    }
    if let Some(page) = crate::ui::community::render(app, window, cx) {
        return page;
    }
    if app.sel.channel.is_none() && app.sel.guild.is_some_and(crate::ui::join_flow::is_lurking) {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(crate::theme::z(16.))
            .child(crate::t!("join_flow.preview_no_channels"))
            .into_any_element();
    }
    if app.sel.guild.is_none() && app.nav.home == HomeView::DarkcordAi {
        return framed_top(darkcord_ai_panel(app, cx));
    }
    if app.sel.guild.is_none() && app.nav.home == HomeView::Shop {
        return framed_top(crate::ui::shop_page::render(app, window, cx));
    }
    if app.sel.guild.is_none() && app.nav.home == HomeView::Quests {
        return framed_top(crate::ui::quests_page::render(app, window, cx));
    }
    if app.sel.guild.is_none() && app.nav.home == HomeView::Nitro {
        return framed_top(nitro::render(app, window, cx));
    }
    if app.side.favorites_view && app.sel.channel.is_none() {
        return crate::ui::favorites::empty_page(cx);
    }
    if app.sel.guild.is_none() && app.nav.home != HomeView::Dm {
        friends::render(app, window, cx).into_any_element()
    } else {
        crate::ui::chat::render(app, window, cx, false).into_any_element()
    }
}

pub fn overlay(app: &mut PhoenixApp, window: &mut Window, cx: &mut Context<PhoenixApp>) -> Option<AnyElement> {
    if let Some(form) = crate::ui::member_application::render(app, window, cx) {
        return Some(form);
    }
    if let Some(screen) = crate::ui::join_flow::render_screen(app, cx) {
        return Some(screen);
    }
    app.prepare_invite_dialog(window, cx);
    let ov = app.nav.overlay.clone()?;
    let above_modal = matches!(ov, Overlay::InviteLink(_)) && crate::actions::with_modal(|m| m.is_some());
    let el = match ov {
        Overlay::Topic(ch) => topic::render(app, ch, cx),
        other => crate::ui::invite::render(app, &other, window, cx),
    };
    Some(if above_modal { crate::media::lru::deferred(el).with_priority(26).into_any_element() } else { el })
}

impl PhoenixApp {
    pub fn on_nav_event(&mut self, ev: NavEvent, _cx: &mut Context<Self>) {
        let threads_changed = match &ev {
            NavEvent::Snapshot { .. } | NavEvent::ThreadUpsert(_) | NavEvent::ThreadDelete(_) => true,
            NavEvent::ThreadActive(t) => self.sel.channel == Some(t.id),
            _ => false,
        };
        let extras = matches!(ev, NavEvent::Extras(_) | NavEvent::Snapshot { .. });
        self.nav.apply(ev);
        if threads_changed || extras {
            self.rebuild_sidebar();
        }
    }

    pub fn refresh_relationships(&mut self, cx: &mut Context<Self>) {
        self.fetch_relationships(true, cx);
    }

    fn fetch_relationships(&mut self, retry: bool, cx: &mut Context<Self>) {
        let account = self.me.id;
        let revision = self.nav.relationship_revision;
        self.nav_request(NavRequest::FetchRelationships, cx, move |app, reply, cx| {
            if app.me.id != account || app.screen != crate::app::Screen::Main {
                return;
            }
            if let Ok(NavReply::Relationships { records, users }) = reply {
                if app.nav.relationship_revision == revision {
                    for user in users {
                        app.users.entry(user.id).or_insert(user);
                    }
                    app.nav.replace_relationships(records);
                } else if retry {
                    app.fetch_relationships(false, cx);
                }
            }
        });
    }

    pub fn nav_after_ready(&mut self) {
        if self.nav.prefs_loaded {
            return;
        }
        self.nav.prefs_loaded = true;
        phoenix_home_ui::nav::apply_prefs(crate::ui::home::data::load_prefs(), &mut self.sel, &mut self.side, &mut self.nav, crate::ui::switcher::HISTORY);
    }

    pub fn nav_channel_selected(&mut self, guild: Option<Id>) {
        self.nav.channel_selected(guild);
        self.save_nav_prefs();
    }

    pub fn save_nav_prefs(&self) {
        let prefs = phoenix_home_ui::nav::collect_prefs(&self.sel, &self.side, &self.nav, |g| self.guilds.iter().any(|x| x.id == g));
        crate::ui::home::data::store_prefs(&prefs);
    }

    pub fn toggle_category_saved(&mut self, id: Id, cx: &mut Context<Self>) {
        self.toggle_category(id, cx);
        if self.side.favorites_view {
            crate::ui::favorites::sync_collapsed(self, id, cx);
        }
        self.save_nav_prefs();
    }

    pub fn open_home_view(&mut self, view: HomeView, cx: &mut Context<Self>) {
        if self.sel.guild.is_some() {
            self.select_guild(None, cx);
        }
        self.remember_chat_position();
        if view == HomeView::Shop {
            phoenix_shop_ui::game_shop::close_game_shop();
        }
        self.nav.home = view;
        self.chat.create_thread = None;
        self.sel.channel = None;
        self.sel.last_channel.remove(&None);
        self.save_nav_prefs();
        cx.notify();
    }

    pub fn select_thread(&mut self, id: Id, cx: &mut Context<Self>) {
        self.refuse_trap_in_agent_session(id);
        if let Some(t) = self.nav.find_thread(id).cloned() {
            self.channels.entry(id).or_insert(t);
            self.select_channel(id, cx);
        }
    }

    pub fn toggle_folder(&mut self, folder: u64, cx: &mut Context<Self>) {
        self.nav.toggle_folder(folder);
        self.save_nav_prefs();
        cx.notify();
    }

    pub fn nav_request(
        &mut self,
        req: NavRequest,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut Self, Result<NavReply, BackendError>, &mut Context<Self>) + 'static,
    ) {
        let fut = self.backend.nav(req);
        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                done(this, res, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_dm_with(&mut self, user: Id, cx: &mut Context<Self>) {
        if let Some(existing) = self
            .dms
            .iter()
            .copied()
            .find(|d| self.channels.get(d).is_some_and(|c| c.voice_users.first() == Some(&user) && self.nav.extras.get(d).is_none_or(|e| e.recipients <= 1)))
        {
            self.select_channel(existing, cx);
            return;
        }
        self.nav_request(NavRequest::OpenDm(user), cx, |this, res, cx| {
            if let Ok(NavReply::Channel(ch)) = res {
                let id = ch.id;
                this.channels.entry(id).or_insert(ch);
                if !this.dms.contains(&id) {
                    this.place_dm(id);
                }
                this.rebuild_sidebar();
                this.select_channel(id, cx);
            }
        });
    }

    pub fn place_dm(&mut self, id: Id) {
        let backend = &self.backend;
        phoenix_home_ui::nav::place_dm(&mut self.dms, id, |d| backend.channel_last_message(d).unwrap_or(d).0);
    }

    pub fn close_dm(&mut self, id: Id, cx: &mut Context<Self>) {
        self.dms.retain(|d| *d != id);
        if self.sel.channel == Some(id) {
            self.open_home_view(HomeView::Friends, cx);
        }
        self.rebuild_sidebar();
        self.nav_request(NavRequest::CloseDm(id), cx, |_, _, _| {});
    }

    pub fn show_overlay(&mut self, ov: Overlay, cx: &mut Context<Self>) {
        self.nav.open_overlay(ov);
        cx.notify();
    }

    pub fn close_overlay(&mut self, cx: &mut Context<Self>) {
        self.nav.clear_overlay();
        cx.notify();
    }

    pub fn stub(&mut self, what: &str, cx: &mut Context<Self>) {
        self.show_overlay(Overlay::Stub(SharedString::from(what.to_owned())), cx);
    }
}


fn darkcord_ai_panel(_app: &PhoenixApp, cx: &mut Context<PhoenixApp>) -> AnyElement {
    let (provider, model, has_key, temp, ollama_url, ollama_model, num_ctx, json_mode, json_schema) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.get_str("darkcordAI", "provider", "ollama"),
            c.get_str("darkcordAI", "model", ""),
            !c.get_str("darkcordAI", "apiKey", "").is_empty(),
            c.get_value("darkcordAI", "temperature").and_then(|v| v.as_f64()).unwrap_or(0.7),
            c.get_str("darkcordAI", "ollamaUrl", "http://127.0.0.1:11434"),
            c.get_str("darkcordAI", "ollamaModel", ""),
            c.get_value("darkcordAI", "numCtx").and_then(|v| v.as_u64()).unwrap_or(8192),
            c.get_str("darkcordAI", "jsonMode", "off"),
            c.get_str("darkcordAI", "jsonSchema", ""),
        )
    };

    let ost = ollama::snapshot();
    let last_path = phoenix_darkcord::darkcord_data_dir().join("darkcord_ai_last.json");
    let disk_json = std::fs::read_to_string(&last_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
    let last_prompt = if !ost.last_prompt.is_empty() {
        Some(ost.last_prompt.clone())
    } else {
        disk_json.as_ref().and_then(|v| v.get("message").or_else(|| v.get("prompt")).and_then(|x| x.as_str()).map(|x| x.to_string()))
    };
    let last_reply = if !ost.last_reply.is_empty() {
        Some(ost.last_reply.clone())
    } else {
        disk_json.as_ref().and_then(|v| v.get("reply").and_then(|x| x.as_str()).map(|x| x.to_string()))
    };

    let active_model = if !ollama_model.is_empty() {
        ollama_model.clone()
    } else if !model.is_empty() {
        model.clone()
    } else if let Some(first) = ost.models.first() {
        first.name.clone()
    } else {
        "llama3.2".to_string()
    };

    let ee_new = cx.entity().clone();
    let ee_prov = cx.entity().clone();
    let ee_temp = cx.entity().clone();
    let ee_ctx = cx.entity().clone();
    let ee_ctx_custom = cx.entity().clone();
    let ee_fmt = cx.entity().clone();
    let ee_schema = cx.entity().clone();
    let ee_url = cx.entity().clone();
    let ee_scan = cx.entity().clone();
    let ee_custom_model = cx.entity().clone();
    let ee_clear = cx.entity().clone();
    let ee_copy = cx.entity().clone();
    let ee_refresh = cx.entity().clone();
    let ee_ask = cx.entity().clone();

    let ollama_url_scan = ollama_url.clone();
    let ollama_url_edit = ollama_url.clone();
    let ollama_url_send = ollama_url.clone();
    let active_model_custom = active_model.clone();
    let active_model_send = active_model.clone();
    let json_mode_send = json_mode.clone();
    let json_schema_send = json_schema.clone();
    let json_schema_edit = json_schema.clone();
    let copy_text = last_reply.clone().or_else(|| last_prompt.clone()).unwrap_or_default();

    let mut model_list = div().flex().flex_col().gap(crate::theme::z(4.)).max_h(crate::theme::z(160.)).overflow_hidden();
    if ost.models.is_empty() {
        model_list = model_list.child(
            div()
                .text_size(crate::theme::z(10.5))
                .text_color(gpui::rgb(0x9e97b0))
                .child(if ost.loading_models { "Scanning Ollama models..." } else { "Click Refresh Models to load installed Ollama models." }),
        );
    } else {
        for (idx_m, m) in ost.models.iter().take(12).enumerate() {
            let mname = m.name.clone();
            let mname_click = mname.clone();
            let selected = mname == active_model;
            let ee_pick = cx.entity().clone();
            model_list = model_list.child(
                div()
                    .id(format!("dc-ai-model-{idx_m}"))
                    .px(crate::theme::z(8.))
                    .py(crate::theme::z(4.))
                    .rounded(crate::theme::z(6.))
                    .bg(if selected { gpui::rgb(0x7c3aed) } else { gpui::rgb(0x261e38) })
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(crate::theme::z(4.))
                    .on_click(move |_, _, cx| {
                        let mut h = phoenix_darkcord::host().write();
                        h.config_mut().set_value("darkcordAI", "ollamaModel", serde_json::json!(mname_click));
                        h.config_mut().set_value("darkcordAI", "provider", serde_json::json!("ollama"));
                        let _ = h.save_config();
                        drop(h);
                        let label = mname_click.clone();
                        ee_pick.update(cx, |a, cx| {
                            a.parity_toast(format!("Selected Ollama model: {label}"), cx);
                            cx.notify();
                        });
                    })
                    .child(div().text_size(crate::theme::z(11.)).text_color(gpui::rgb(0xffffff)).overflow_hidden().child(mname))
                    .child(div().text_size(crate::theme::z(9.5)).text_color(gpui::rgb(0xd8b4fe)).flex_none().child(m.size_label.clone())),
            );
        }
    }

    let fmt_label = match json_mode.as_str() {
        "json" => "JSON: \"json\"",
        "schema" => "JSON: Custom Schema",
        _ => "JSON: Off (Text)",
    };

    let sidebar = div()
        .w(crate::theme::z(256.))
        .flex_none()
        .h_full()
        .bg(gpui::rgb(0x13101b))
        .border_r_1()
        .border_color(gpui::rgb(0x2d2342))
        .p(crate::theme::z(12.))
        .flex()
        .flex_col()
        .gap(crate::theme::z(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(crate::theme::z(8.))
                .child(
                    gpui::svg()
                        .path(crate::icons::path("mod/robot"))
                        .size(crate::theme::z(20.))
                        .text_color(gpui::Hsla::from(gpui::rgb(0xc084fc))),
                )
                .child(
                    div()
                        .text_size(crate::theme::z(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0xf5f2ff))
                        .child("Darkcord AI"),
                )
                .child(
                    div()
                        .px(crate::theme::z(6.))
                        .py(crate::theme::z(1.))
                        .rounded_full()
                        .bg(gpui::rgb(0x7c3aed))
                        .text_size(crate::theme::z(9.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(gpui::rgb(0xffffff))
                        .child("OLLAMA"),
                ),
        )
        .child(
            div()
                .id("dc-ai-new-chat")
                .px(crate::theme::z(10.))
                .py(crate::theme::z(6.))
                .rounded(crate::theme::z(7.))
                .bg(gpui::rgb(0x7c3aed))
                .text_size(crate::theme::z(12.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(gpui::rgb(0xffffff))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    ollama::clear_chat();
                    ee_new.update(cx, |a, cx| {
                        a.parity_toast("Started a new Darkcord AI chat.", cx);
                        cx.notify();
                    });
                })
                .child("+ New Chat"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(crate::theme::z(6.))
                .p(crate::theme::z(8.))
                .rounded(crate::theme::z(8.))
                .bg(gpui::rgb(0x1a1526))
                .border_1()
                .border_color(gpui::rgb(0x2d2342))
                .child(div().text_size(crate::theme::z(10.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xc084fc)).child("PROVIDER & OLLAMA"))
                .child(
                    div()
                        .id("dc-ai-cycle-provider")
                        .px(crate::theme::z(8.))
                        .py(crate::theme::z(4.))
                        .rounded(crate::theme::z(6.))
                        .bg(gpui::rgb(0x261e38))
                        .text_size(crate::theme::z(11.5))
                        .text_color(gpui::rgb(0xf5f2ff))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            let mut h = phoenix_darkcord::host().write();
                            let cur = h.config().get_str("darkcordAI", "provider", "ollama");
                            let next = match cur.as_str() {
                                "ollama" => "auto",
                                "auto" => "groq",
                                _ => "ollama",
                            };
                            h.config_mut().set_value("darkcordAI", "provider", serde_json::json!(next));
                            let _ = h.save_config();
                            drop(h);
                            ee_prov.update(cx, |a, cx| {
                                a.parity_toast(format!("Darkcord AI provider -> {next}"), cx);
                                cx.notify();
                            });
                        })
                        .child(format!("Mode: {provider}")),
                )
                .child(
                    div()
                        .id("dc-ai-ollama-url")
                        .px(crate::theme::z(8.))
                        .py(crate::theme::z(4.))
                        .rounded(crate::theme::z(6.))
                        .bg(gpui::rgb(0x261e38))
                        .text_size(crate::theme::z(10.5))
                        .text_color(gpui::rgb(0xd8b4fe))
                        .cursor_pointer()
                        .on_click(move |_, _, _cx| {
                            let ee_sub = ee_url.clone();
                            let cur_url = ollama_url_edit.clone();
                            crate::actions::open_modal(
                                crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                    title: gpui::SharedString::from("Ollama Server URL"),
                                    subtitle: Some(gpui::SharedString::from("Default: http://127.0.0.1:11434")),
                                    fields: vec![crate::ui::modals::Field::new("URL".into(), "http://127.0.0.1:11434".into(), cur_url)],
                                    choices: Vec::new(),
                                    choice: None,
                                    check: None,
                                    submit: gpui::SharedString::from("Save"),
                                    danger: false,
                                    preview: None,
                                    width: 400.,
                                    on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                        let u = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                        if !u.is_empty() {
                                            let mut h = phoenix_darkcord::host().write();
                                            h.config_mut().set_value("darkcordAI", "ollamaUrl", serde_json::json!(u));
                                            let _ = h.save_config();
                                            drop(h);
                                            ollama::refresh_models_async(u.clone());
                                        }
                                        crate::actions::close_modal();
                                        {
                                            a.parity_toast("Updated Ollama URL & scanning models.", cx);
                                            cx.notify();
                                        };
                                    }),
                                }),
                                None,
                            );
                        })
                        .child(format!("URL: {ollama_url}")),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(crate::theme::z(4.))
                        .child(
                            div()
                                .id("dc-ai-scan-models")
                                .flex_1()
                                .px(crate::theme::z(6.))
                                .py(crate::theme::z(4.))
                                .rounded(crate::theme::z(6.))
                                .bg(gpui::rgb(0x4c1d95))
                                .text_size(crate::theme::z(10.5))
                                .text_color(gpui::rgb(0xffffff))
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    ollama::refresh_models_async(ollama_url_scan.clone());
                                    ee_scan.update(cx, |a, cx| {
                                        a.parity_toast("Scanning Ollama models...", cx);
                                        cx.notify();
                                    });
                                })
                                .child("Refresh Models"),
                        )
                        .child(
                            div()
                                .id("dc-ai-custom-model")
                                .px(crate::theme::z(6.))
                                .py(crate::theme::z(4.))
                                .rounded(crate::theme::z(6.))
                                .bg(gpui::rgb(0x261e38))
                                .text_size(crate::theme::z(10.5))
                                .text_color(gpui::rgb(0xf5f2ff))
                                .cursor_pointer()
                                .on_click(move |_, _, _cx| {
                                    let ee_sub = ee_custom_model.clone();
                                    let cur = active_model_custom.clone();
                                    crate::actions::open_modal(
                                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                            title: gpui::SharedString::from("Custom Ollama Model"),
                                            subtitle: Some(gpui::SharedString::from("Enter any model name/tag (any size: 0.5B to 405B+, GGUF, custom Modelfile).")),
                                            fields: vec![crate::ui::modals::Field::new("Model".into(), "qwen2.5:32b, llama3.3:70b, deepseek-r1:14b...".into(), cur)],
                                            choices: Vec::new(),
                                            choice: None,
                                            check: None,
                                            submit: gpui::SharedString::from("Use Model"),
                                            danger: false,
                                            preview: None,
                                            width: 420.,
                                            on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                                let m = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                                if !m.is_empty() {
                                                    let mut h = phoenix_darkcord::host().write();
                                                    h.config_mut().set_value("darkcordAI", "ollamaModel", serde_json::json!(m));
                                                    h.config_mut().set_value("darkcordAI", "provider", serde_json::json!("ollama"));
                                                    let _ = h.save_config();
                                                }
                                                crate::actions::close_modal();
                                                {
                                                    a.parity_toast(format!("Model set to {m}"), cx);
                                                    cx.notify();
                                                };
                                            }),
                                        }),
                                        None,
                                    );
                                })
                                .child("Custom"),
                        ),
                )
                .child(model_list)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(crate::theme::z(4.))
                        .child(
                            div()
                                .id("dc-ai-cycle-temp")
                                .flex_1()
                                .px(crate::theme::z(6.))
                                .py(crate::theme::z(4.))
                                .rounded(crate::theme::z(6.))
                                .bg(gpui::rgb(0x261e38))
                                .text_size(crate::theme::z(10.5))
                                .text_color(gpui::rgb(0xf5f2ff))
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_value("darkcordAI", "temperature").and_then(|v| v.as_f64()).unwrap_or(0.7);
                                    let next = if cur < 0.4 { 0.7 } else if cur < 0.9 { 1.0 } else { 0.2 };
                                    h.config_mut().set_value("darkcordAI", "temperature", serde_json::json!(next));
                                    let _ = h.save_config();
                                    drop(h);
                                    ee_temp.update(cx, |a, cx| {
                                        a.parity_toast(format!("Temperature -> {next:.1}"), cx);
                                        cx.notify();
                                    });
                                })
                                .child(format!("Temp: {temp:.1}")),
                        )
                        .child(
                            div()
                                .id("dc-ai-cycle-ctx")
                                .flex_1()
                                .px(crate::theme::z(6.))
                                .py(crate::theme::z(4.))
                                .rounded(crate::theme::z(6.))
                                .bg(gpui::rgb(0x261e38))
                                .text_size(crate::theme::z(10.5))
                                .text_color(gpui::rgb(0xf5f2ff))
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_value("darkcordAI", "numCtx").and_then(|v| v.as_u64()).unwrap_or(8192);
                                    let next = match cur {
                                        0..=4096 => 8192,
                                        4097..=8192 => 16384,
                                        8193..=16384 => 32768,
                                        16385..=32768 => 65536,
                                        32769..=65536 => 131072,
                                        _ => 4096,
                                    };
                                    h.config_mut().set_value("darkcordAI", "numCtx", serde_json::json!(next));
                                    let _ = h.save_config();
                                    drop(h);
                                    ee_ctx.update(cx, |a, cx| {
                                        a.parity_toast(format!("Context (num_ctx) -> {next}"), cx);
                                        cx.notify();
                                    });
                                })
                                .child(format!("Ctx: {num_ctx}")),
                        ),
                )
                .child(
                    div()
                        .id("dc-ai-custom-ctx")
                        .px(crate::theme::z(6.))
                        .py(crate::theme::z(3.))
                        .rounded(crate::theme::z(6.))
                        .bg(gpui::rgb(0x201930))
                        .text_size(crate::theme::z(10.))
                        .text_color(gpui::rgb(0xc4bdd6))
                        .cursor_pointer()
                        .on_click(move |_, _, _cx| {
                            let ee_sub = ee_ctx_custom.clone();
                            crate::actions::open_modal(
                                crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                    title: gpui::SharedString::from("Custom Context Window (num_ctx)"),
                                    subtitle: Some(gpui::SharedString::from("Any positive integer token count (e.g. 2048, 8192, 32768, 131072, 262144).")),
                                    fields: vec![crate::ui::modals::Field::new("num_ctx".into(), "8192".into(), num_ctx.to_string())],
                                    choices: Vec::new(),
                                    choice: None,
                                    check: None,
                                    submit: gpui::SharedString::from("Set Context"),
                                    danger: false,
                                    preview: None,
                                    width: 380.,
                                    on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                        let parsed = vals.first().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(8192).max(256);
                                        let mut h = phoenix_darkcord::host().write();
                                        h.config_mut().set_value("darkcordAI", "numCtx", serde_json::json!(parsed));
                                        let _ = h.save_config();
                                        drop(h);
                                        crate::actions::close_modal();
                                        {
                                            a.parity_toast(format!("num_ctx set to {parsed}"), cx);
                                            cx.notify();
                                        };
                                    }),
                                }),
                                None,
                            );
                        })
                        .child("Set Custom num_ctx..."),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(crate::theme::z(4.))
                        .child(
                            div()
                                .id("dc-ai-json-mode")
                                .flex_1()
                                .px(crate::theme::z(6.))
                                .py(crate::theme::z(4.))
                                .rounded(crate::theme::z(6.))
                                .bg(gpui::rgb(0x261e38))
                                .text_size(crate::theme::z(10.5))
                                .text_color(gpui::rgb(0xf5f2ff))
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().get_str("darkcordAI", "jsonMode", "off");
                                    let next = match cur.as_str() {
                                        "off" => "json",
                                        "json" => "schema",
                                        _ => "off",
                                    };
                                    h.config_mut().set_value("darkcordAI", "jsonMode", serde_json::json!(next));
                                    let _ = h.save_config();
                                    drop(h);
                                    ee_fmt.update(cx, |a, cx| {
                                        a.parity_toast(format!("Output format -> {next}"), cx);
                                        cx.notify();
                                    });
                                })
                                .child(fmt_label),
                        )
                        .child(
                            div()
                                .id("dc-ai-edit-schema")
                                .px(crate::theme::z(6.))
                                .py(crate::theme::z(4.))
                                .rounded(crate::theme::z(6.))
                                .bg(gpui::rgb(0x201930))
                                .text_size(crate::theme::z(10.5))
                                .text_color(gpui::rgb(0xd8b4fe))
                                .cursor_pointer()
                                .on_click(move |_, _, _cx| {
                                    let ee_sub = ee_schema.clone();
                                    let cur_s = json_schema_edit.clone();
                                    crate::actions::open_modal(
                                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                                            title: gpui::SharedString::from("JSON Format Schema"),
                                            subtitle: Some(gpui::SharedString::from("Paste any valid JSON Schema object for structured Ollama output.")),
                                            fields: vec![crate::ui::modals::Field::new("Schema".into(), r#"{"type":"object","properties":{...}}"#.into(), cur_s).rows(4)],
                                            choices: Vec::new(),
                                            choice: None,
                                            check: None,
                                            submit: gpui::SharedString::from("Save Schema"),
                                            danger: false,
                                            preview: None,
                                            width: 460.,
                                            on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                                let sc = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                                let mut h = phoenix_darkcord::host().write();
                                                h.config_mut().set_value("darkcordAI", "jsonSchema", serde_json::json!(sc));
                                                h.config_mut().set_value("darkcordAI", "jsonMode", serde_json::json!("schema"));
                                                let _ = h.save_config();
                                                drop(h);
                                                crate::actions::close_modal();
                                                {
                                                    a.parity_toast("Saved JSON schema for Ollama.", cx);
                                                    cx.notify();
                                                };
                                            }),
                                        }),
                                        None,
                                    );
                                })
                                .child("Schema"),
                        ),
                )
                .child(div().text_size(crate::theme::z(10.5)).text_color(gpui::rgb(0x9e97b0)).child(format!("Active: {active_model}")))
                .child(div().text_size(crate::theme::z(10.5)).text_color(gpui::rgb(if has_key { 0x4ade80 } else { 0xfbbf24 })).child(if has_key { "Groq API Key: Configured" } else { "Groq API Key: Not set" })),
        );

    let mut status_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(crate::theme::z(8.));
    if !ost.status.is_empty() {
        status_bar = status_bar.child(div().text_size(crate::theme::z(11.)).text_color(gpui::rgb(0xc4bdd6)).child(ost.status.clone()));
    } else {
        status_bar = status_bar.child(div().text_size(crate::theme::z(11.)).text_color(gpui::rgb(0x9e97b0)).child(format!("Ready · {active_model} · ctx {num_ctx}")));
    }
    status_bar = status_bar.child(
        div()
            .id("dc-ai-refresh-reply")
            .px(crate::theme::z(8.))
            .py(crate::theme::z(3.))
            .rounded(crate::theme::z(5.))
            .bg(gpui::rgb(0x261e38))
            .text_size(crate::theme::z(10.5))
            .text_color(gpui::rgb(0xd8b4fe))
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                ee_refresh.update(cx, |_, cx| cx.notify());
            })
            .child("Refresh"),
    );

    let main_body = if let Some(prompt_txt) = last_prompt {
        let mut col = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(crate::theme::z(12.))
            .child(status_bar)
            .child(
                div()
                    .p(crate::theme::z(14.))
                    .rounded(crate::theme::z(10.))
                    .bg(gpui::rgb(0x231a38))
                    .border_1()
                    .border_color(gpui::rgb(0x5b3fa0))
                    .flex()
                    .flex_col()
                    .gap(crate::theme::z(6.))
                    .child(div().text_size(crate::theme::z(11.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xc084fc)).child("YOU"))
                    .child(div().text_size(crate::theme::z(13.5)).text_color(gpui::rgb(0xf5f2ff)).child(prompt_txt)),
            );
        let reply_content = if !ost.last_error.is_empty() {
            ost.last_error.clone()
        } else if let Some(r) = last_reply {
            r
        } else if ost.generating {
            format!("Generating response with {active_model} (ctx {num_ctx})... Click Refresh in a moment.")
        } else {
            "Prompt saved. Click Ask Darkcord AI to send to Ollama.".to_string()
        };
        let reply_color = if !ost.last_error.is_empty() { 0xfca5a5 } else { 0xe9e4f5 };
        col = col.child(
            div()
                .p(crate::theme::z(14.))
                .rounded(crate::theme::z(10.))
                .bg(gpui::rgb(0x181423))
                .border_1()
                .border_color(gpui::rgb(0x2d2342))
                .flex()
                .flex_col()
                .gap(crate::theme::z(6.))
                .child(div().text_size(crate::theme::z(11.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xa855f7)).child(format!("DARKCORD AI ({active_model})")))
                .child(div().text_size(crate::theme::z(13.)).text_color(gpui::rgb(reply_color)).child(reply_content)),
        );
        col
    } else {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(crate::theme::z(10.))
            .child(status_bar)
            .child(
                gpui::svg()
                    .path(crate::icons::path("mod/robot"))
                    .size(crate::theme::z(44.))
                    .text_color(gpui::Hsla::from(gpui::rgb(0xa855f7))),
            )
            .child(div().text_size(crate::theme::z(20.)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(gpui::rgb(0xf5f2ff)).child("Welcome to Darkcord AI"))
            .child(div().text_size(crate::theme::z(12.5)).text_color(gpui::rgb(0x9e97b0)).child("Click Refresh Models to pick any local Ollama model, set any num_ctx, or enable JSON/schema output."))
    };

    let footer = div()
        .pt(crate::theme::z(10.))
        .border_t_1()
        .border_color(gpui::rgb(0x2d2342))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(crate::theme::z(8.))
        .child(
            div()
                .id("dc-ai-prompt-btn")
                .flex_1()
                .px(crate::theme::z(14.))
                .py(crate::theme::z(10.))
                .rounded(crate::theme::z(8.))
                .bg(gpui::rgb(0x1f192d))
                .border_1()
                .border_color(gpui::rgb(0x433166))
                .text_size(crate::theme::z(13.))
                .text_color(gpui::rgb(0xb4a9cf))
                .cursor_pointer()
                .on_click(move |_, _, _cx| {
                    let ee_sub = ee_ask.clone();
                    let u = ollama_url_send.clone();
                    let m = active_model_send.clone();
                    let jm = json_mode_send.clone();
                    let js = json_schema_send.clone();
                    crate::actions::open_modal(
                        crate::ui::modals::Modal::Form(crate::ui::modals::Form {
                            title: gpui::SharedString::from("Ask Darkcord AI"),
                            subtitle: Some(gpui::SharedString::from(format!("Ollama model: {m} · num_ctx: {num_ctx} · format: {jm}"))),
                            fields: vec![crate::ui::modals::Field::new(
                                gpui::SharedString::from("Prompt"),
                                gpui::SharedString::from("Ask anything..."),
                                String::new(),
                            ).rows(3)],
                            choices: Vec::new(),
                            choice: None,
                            check: None,
                            submit: gpui::SharedString::from("Send"),
                            danger: false,
                            preview: None,
                            width: 480.,
                            on_submit: std::rc::Rc::new(move |a, vals, _, cx| {
                                let msg = vals.first().map(|s| s.trim().to_string()).unwrap_or_default();
                                if !msg.is_empty() {
                                    ollama::send_chat_async(u.clone(), m.clone(), msg, temp, num_ctx, jm.clone(), js.clone());
                                }
                                crate::actions::close_modal();
                                {
                                    a.parity_toast(format!("Sent prompt to {m}."), cx);
                                    cx.notify();
                                };
                            }),
                        }),
                        None,
                    );
                })
                .child("Ask Darkcord AI..."),
        )
        .child(
            div()
                .id("dc-ai-copy")
                .px(crate::theme::z(12.))
                .py(crate::theme::z(10.))
                .rounded(crate::theme::z(8.))
                .bg(gpui::rgb(0x261e38))
                .text_size(crate::theme::z(12.))
                .text_color(gpui::rgb(0xf5f2ff))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy_text.clone()));
                    ee_copy.update(cx, |a, cx| a.parity_toast("Copied Darkcord AI text.", cx));
                })
                .child("Copy"),
        )
        .child(
            div()
                .id("dc-ai-clear")
                .px(crate::theme::z(12.))
                .py(crate::theme::z(10.))
                .rounded(crate::theme::z(8.))
                .bg(gpui::rgb(0x3a1d28))
                .text_size(crate::theme::z(12.))
                .text_color(gpui::rgb(0xffb4c1))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    ollama::clear_chat();
                    ee_clear.update(cx, |a, cx| {
                        a.parity_toast("Cleared Darkcord AI history.", cx);
                        cx.notify();
                    });
                })
                .child("Clear"),
        );

    let main_pane = div()
        .flex_1()
        .h_full()
        .bg(gpui::rgb(0x0f0c15))
        .p(crate::theme::z(20.))
        .flex()
        .flex_col()
        .gap(crate::theme::z(12.))
        .child(main_body)
        .child(footer);

    div()
        .size_full()
        .flex()
        .flex_row()
        .bg(gpui::rgb(0x0f0c15))
        .child(sidebar)
        .child(main_pane)
        .into_any_element()
}
