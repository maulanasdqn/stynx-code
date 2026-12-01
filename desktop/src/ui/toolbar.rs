use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::{
    App, Entity, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::ChatState;
use crate::ui::theme;

pub const TOOLBAR_HEIGHT: f32 = 52.;

pub fn render(
    app: &Entity<AppState>,
    chat: &Entity<ChatState>,
    _window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let palette = *theme::get_palette(cx);
    let state = app.read(cx);
    let streaming = chat.read(cx).is_streaming();
    let mode = state.view_mode();
    let show_sidebar = state.show_sidebar();
    let show_files = state.show_files();
    let failed = state.status() == "Init failed";
    let status = state.status().clone();
    let subtitle = state
        .session_settings()
        .map(|info| if info.project_name.is_empty() { info.model_id.clone() } else { info.project_name.clone() })
        .unwrap_or_default();

    let sidebar_toggle = {
        let app = app.clone();
        Button::new("toggle-sidebar")
            .ghost()
            .small()
            .icon(IconName::PanelLeft)
            .tooltip(if show_sidebar { "Hide sidebar" } else { "Show sidebar" })
            .selected(show_sidebar)
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| {
                    let show = !app.show_sidebar();
                    app.set_show_sidebar(show, cx)
                })
            })
    };

    let mode_switch = {
        let app = app.clone();
        ButtonGroup::new("view-mode")
            .small()
            .outline()
            .child(
                Button::new("mode-chat")
                    .icon(IconName::MessagesSquare)
                    .label("Chat")
                    .selected(mode == ViewMode::Chat),
            )
            .child(
                Button::new("mode-code")
                    .icon(IconName::CodeXml)
                    .label("Code")
                    .selected(mode == ViewMode::Code),
            )
            .on_click(move |selected, _, cx| {
                let next = if selected.contains(&1) { ViewMode::Code } else { ViewMode::Chat };
                app.update(cx, |app, cx| app.set_view_mode(next, cx));
            })
    };

    let status_pill = h_flex()
        .gap_2()
        .h(px(28.))
        .px_4()
        .rounded_full()
        .bg(palette.hover)
        .map(|pill| {
            if streaming {
                pill.child(Spinner::new().xsmall().color(palette.secondary))
            } else {
                pill.child(
                    div()
                        .size(px(6.))
                        .rounded_full()
                        .bg(if failed { palette.red } else { palette.green }),
                )
            }
        })
        .child(div().text_xs().text_color(palette.secondary).child(status));

    let history = {
        let app = app.clone();
        let chat = chat.clone();
        Button::new("history")
            .ghost()
            .small()
            .icon(IconName::Clock)
            .tooltip("Recent sessions")
            .disabled(streaming)
            .dropdown_menu_with_anchor(gpui_kit::Anchor::TopRight, move |menu, _, cx| {
                let sessions = app.read(cx).sessions().to_vec();
                if sessions.is_empty() {
                    return menu.item(PopupMenuItem::new("No saved sessions").disabled(true));
                }
                sessions.into_iter().fold(menu.max_h(px(420.)).scrollable(true), |menu, summary| {
                    let chat = chat.clone();
                    let title = if summary.title.is_empty() { "Untitled".to_string() } else { summary.title };
                    menu.item(
                        PopupMenuItem::new(format!("{title}  —  {} messages", summary.message_count))
                            .on_click(move |_, _, cx| {
                                let id = summary.id.clone();
                                chat.update(cx, |chat, cx| chat.open_session(id, cx));
                            }),
                    )
                })
            })
    };

    let new_session = {
        let chat = chat.clone();
        Button::new("new-session")
            .ghost()
            .small()
            .icon(IconName::SquarePen)
            .tooltip("New session")
            .disabled(streaming)
            .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.start_new_session(cx)))
    };

    let files_toggle = {
        let app = app.clone();
        Button::new("toggle-files")
            .ghost()
            .small()
            .icon(IconName::PanelRight)
            .tooltip("Toggle file changes")
            .selected(show_files)
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| {
                    let show = !app.show_files();
                    app.set_show_files(show, cx)
                })
            })
    };

    TitleBar::new().h(px(TOOLBAR_HEIGHT)).child(
        h_flex()
            .flex_1()
            .h_full()
            .pr_3()
            .gap_3()
            .child(sidebar_toggle)
            .child(
                v_flex()
                    .min_w_0()
                    .child(div().text_sm().font_weight(gpui_kit::FontWeight::BOLD).child("Stynx"))
                    .when(!subtitle.is_empty(), |titles| {
                        titles.child(
                            div().text_xs().text_color(palette.secondary).truncate().child(subtitle),
                        )
                    }),
            )
            .child(mode_switch)
            .child(div().flex_1())
            .child(status_pill)
            .child(
                h_flex()
                    .gap_1()
                    .child(history)
                    .child(new_session)
                    .when(mode == ViewMode::Chat, |group| group.child(files_toggle)),
            ),
    )
}
