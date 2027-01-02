use phoenix_chat_ui::history::HistoryHost as _;
use gpui::{Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, prelude::*};

pub use phoenix_shell_ui::title_bar::*;

use crate::{
    app::PhoenixApp,
    assets::Icon,
    theme::{c, generated::idx, m, tok, z, zoom},
    ui::{home::data::HomeView, icon},
};

fn title(app: &PhoenixApp) -> Option<(Icon, SharedString)> {
    if crate::ui::discovery::current().is_some() {
        return Some((Icon::Compass, crate::t!("discovery.title")));
    }
    if app.side.favorites_view {
        return Some((Icon::Hash, crate::t!("fav.title")));
    }
    if let Some(g) = app.sel.guild.and_then(|g| app.guilds.iter().find(|x| x.id == g)) {
        return Some((Icon::Hash, g.name.clone()));
    }
    Some(match app.nav.home {
        HomeView::Dm => (Icon::Clyde, crate::t!("dm.title")),
        HomeView::Nitro => (Icon::Nitro, crate::t!("settings.page.nitro")),
        HomeView::Shop => (Icon::Shop, crate::t!("dm.shop")),
        HomeView::DarkcordAi => (Icon::Clyde, gpui::SharedString::from("Darkcord AI")),
        HomeView::Quests => (Icon::Quests, crate::t!("dm.quests")),
        HomeView::Friends => (Icon::Friends, crate::t!("friends.title")),
        HomeView::MessageRequests => return None,
    })
}

pub fn render(app: &PhoenixApp, window: &gpui::Window, cx: &mut Context<PhoenixApp>) -> impl IntoElement {
    let vw = record_viewport(window);
    let heading = title(app);
    let (can_back, can_forward) = (crate::shortcuts::keymap::history_can(true), crate::shortcuts::keymap::history_can(false));
    let favorites = app.side.favorites_view && crate::ui::discovery::current().is_none();
    let guild = app.sel.guild.filter(|_| crate::ui::discovery::current().is_none() && !favorites).and_then(|g| app.guilds.iter().find(|x| x.id == g));
    crate::ui::window_chrome::drag_region(div().id("app-title-bar"))
        .h(z(m::TITLE_BAR_H))
        .flex_none()
        .w_full()
        .relative()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .when_some(heading, |d, (glyph, text)| d.child(
                    div()
                        .max_w(z(title_max_w(vw)))
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(z(8.))
                        .text_size(z(14.))
                        .line_height(z(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c(tok(idx::TEXT_DEFAULT)))
                        .map(|d| match guild {
                            _ if favorites => d.child(
                                gpui::svg()
                                    .path(crate::icons::path("star"))
                                    .size(z(18.))
                                    .flex_none()
                                    .text_color(c(tok(idx::INTERACTIVE_ICON_DEFAULT))),
                            ),
                            Some(g) => d.child(
                                div()
                                    .flex_none()
                                    .rounded(z(4.))
                                    .overflow_hidden()
                                    .child(crate::ui::invite::guild_icon(Some(&g.icon), &g.name, 16. * zoom())),
                            ),
                            None => d.child(div().flex_none().child(icon(glyph, 18. * zoom(), c(tok(idx::INTERACTIVE_ICON_DEFAULT))))),
                        })
                        .child(div().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(text)),
                )),
        )
        .when(cfg!(windows), |d| d.child(div().absolute().top_0().bottom_0().left(z(80.)).right(z(420.)).window_control_area(gpui::WindowControlArea::Drag)))
        .child(
            div()
                .relative()
                .w(z(80.))
                .h(z(24.))
                .flex()
                .justify_center()
                .gap(z(2.))
                .child(phoenix_ui_kit::focus_ring::ring(
                    history_arrow(nav_arrow("title-back", "title/back", true, can_back), true, can_back, cx).relative(),
                    phoenix_ui_kit::focus_ring::BACK_KEY,
                    6.,
                ))
                .child(history_arrow(nav_arrow("title-forward", "title/forward", false, can_forward), false, can_forward, cx)),
        )
        .child(
            div()
                .relative()
                .when(!client_decorated(window), |d| d.pr(z(12.)))
                .flex()
                .items_center()
                .gap(z(12.))
                .when(crate::demo_account::shown(), |d| d.child(div().id("title-demo").child(crate::demo_account::badge())))
                .when(crate::automation::allowed(), |d| {
                    d.child(
                        div()
                            .id("title-automation")
                            .px(z(6.))
                            .h(z(18.))
                            .flex()
                            .items_center()
                            .rounded(z(4.))
                            .border_1()
                            .border_color(c(tok(idx::ICON_FEEDBACK_WARNING)))
                            .text_size(z(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(tok(idx::ICON_FEEDBACK_WARNING)))
                            .child("AUTOMATION"),
                    )
                })
                .when(crate::updater::available_release().is_some(), |d| {
                    d.child(
                        bar_button_tinted("title-update", Icon::Download, tok(idx::ICON_FEEDBACK_WARNING), crate::t!("update.titlebar_tip"))
                            .on_click(cx.listener(|a, _, w, cx| {
                                if let crate::updater::UpdateStatus::ReadyToRestart { path, .. } = crate::updater::status() {
                                    a.restart_for_update(path, w, cx);
                                    return;
                                }
                                crate::actions::open_modal(crate::ui::modals::Modal::Update, Some(w));
                                cx.notify();
                            })),
                    )
                })
                .when(!phoenix_darkcord::host().read().config().get_bool("stealthMode", "active", false), |d| {
                    d
                .child(
                    bar_button_tinted("title-darkcord", Icon::Gear, tok(idx::ICON_FEEDBACK_WARNING), "DARKCORD Plugins".into())
                        .on_click(cx.listener(|a, _, _, cx| {
                            crate::ui::settings::open(a, cx);
                            if let Some(s) = a.settings.as_mut() {
                                s.page = crate::ui::settings::Page::DarkcordPlugins;
                            }
                            cx.notify();
                        })),
                )
                .child(
                    bar_button("title-darkcord-logs", Icon::File, false, "DARKCORD Logs & Console".into())
                        .on_click(cx.listener(|a, _, _, cx| {
                            crate::ui::settings::open(a, cx);
                            if let Some(s) = a.settings.as_mut() {
                                s.page = crate::ui::settings::Page::DarkcordLogs;
                            }
                            cx.notify();
                        })),
                )
                .child(
                    bar_button("title-darkcord-frienddm", Icon::Friends, false, "Friend DM".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::FriendDm); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-music", Icon::Headphones, crate::darkcord::soundcord_state().playing, "Darko Music Tool (SoundCord)".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::Music); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-custom-profile", Icon::Friends, false, "Custom Profile".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::CustomProfile); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-private-search", Icon::Compass, false, "Private Search".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::PrivateSearch); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-toolbox", Icon::Gear, false, "DARKCORD Toolbox".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::Toolbox); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-vc-search", Icon::Mic, false, "Voice Channel Search".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::VcSearch); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-soundpad", Icon::Headphones, false, "SoundPad".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::SoundPad); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-event-logs", Icon::File, false, "Event Logs".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::EventLogs); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-share-perms", Icon::Hash, false, "SharePerms".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::SharePerms); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-word-bomb", Icon::Help, false, "Word Bomb".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::WordBomb); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-export-dm", Icon::Download, false, "Export DM".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::ExportDm); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-passcode-lock", Icon::Gear, phoenix_darkcord::host().read().config().get_bool("passcodeLock", "locked", false), "Passcode Lock".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::PasscodeLock); cx.notify(); })),
                )
                .child(
                    bar_button("title-darkcord-dynamic-island", Icon::Compass, crate::ui::dynamic_island::is_active(app), "Dynamic Island".into())
                        .on_click({
                            let e = cx.entity();
                            move |_, _, cx| {
                                {
                                    let mut h = phoenix_darkcord::host().write();
                                    let cur = h.config().enabled.get("DynamicIslande").copied().unwrap_or(true);
                                    if !cur {
                                        h.set_enabled("DynamicIslande", true);
                                        let _ = h.save_config();
                                    } else {
                                        let keep = h.config().get_bool("DynamicIslande", "keepIslandVisible", false);
                                        h.config_mut().set_value("DynamicIslande", "keepIslandVisible", serde_json::json!(!keep));
                                        let _ = h.save_config();
                                    }
                                }
                                crate::ui::dynamic_island::toggle_expanded();
                                e.update(cx, |_, cx| cx.notify());
                            }
                        }),
                )
                .child(
                    bar_button("title-darkcord-voice-sessions", Icon::Mic, !phoenix_darkcord::plugins::hooks::VoiceSessionsPlugin::active_sessions().is_empty(), "Voice Sessions".into())
                        .on_click(cx.listener(|_a, _, _, cx| { crate::ui::darkcord_popouts::toggle(crate::ui::darkcord_popouts::Popout::VoiceSessions); cx.notify(); })),
                )
                })
                .child(
                    bar_button("title-inbox", Icon::Inbox, app.parity.inbox.open, crate::t!("inbox.title"))
                        .on_click(cx.listener(|a, _, _, cx| a.toggle_inbox(cx))),
                )
                .child(bar_button("title-help", Icon::Help, false, crate::t!("title.support")).on_click(cx.listener(|a, _, w, cx| a.open_support(w, cx))))
                .when(client_decorated(window), |d| d.child(win_buttons(cx, close_window))),
        )
}

fn history_arrow(d: gpui::Stateful<gpui::Div>, back: bool, enabled: bool, cx: &mut Context<PhoenixApp>) -> gpui::Stateful<gpui::Div> {
    d.debug_selector(move || if back { "title-back".to_owned() } else { "title-forward".to_owned() })
        .when(enabled, |d| d.on_click(cx.listener(move |a, _, _, cx| {
            a.history_step(back, cx);
            cx.notify();
        })))
}

pub fn login_bar(window: &gpui::Window, cx: &mut Context<PhoenixApp>) -> impl IntoElement {
    crate::ui::window_chrome::drag_region(div().id("login-title-bar"))
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(z(m::TITLE_BAR_H))
        .flex()
        .items_center()
        .justify_end()
        .when(cfg!(windows), |d| d.child(div().absolute().inset_0().right(z(120.)).window_control_area(gpui::WindowControlArea::Drag)))
        .when(client_decorated(window), |d| d.child(win_buttons(cx, close_window)))
}

fn close_window(a: &mut PhoenixApp, w: &mut gpui::Window, _: &mut Context<PhoenixApp>) {
    a.persist_chat_position();
    if a.prefs.local.minimize_to_tray && crate::tray::running() && w.window_controls().minimize {
        w.minimize_window();
    } else {
        w.remove_window();
    }
}
