use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::{
    App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::domain::models::SessionSummary;
use crate::state::app_state::{AppState, ViewMode};
use crate::state::chat::ChatState;
use crate::ui::brand::render_mark;
use crate::ui::theme::{self, Palette};
use crate::ui::providers::OpenRequest;

pub const TOOLBAR_HEIGHT: f32 = 52.;
const TITLE_MARK_SIZE: f32 = 26.;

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
    let subtitle = get_subtitle(state);

    let sidebar_toggle = render_sidebar_toggle(app, state.show_sidebar());
    let mode_switch = render_mode_switch(app, mode);
    let status_pill = render_status_pill(state.status().clone(), streaming, palette);
    let providers = render_providers_button(app);
    let history = render_history_button(app, chat, streaming);
    let new_session = render_new_session_button(chat, streaming);
    let files_toggle = render_files_toggle(app, state.show_files());

    TitleBar::new().h(px(TOOLBAR_HEIGHT)).child(
        h_flex()
            .flex_1()
            .h_full()
            .pr_3()
            .gap_3()
            .child(sidebar_toggle)
            .child(render_titles(subtitle, palette))
            .child(mode_switch)
            .child(div().flex_1())
            .child(status_pill)
            .child(
                h_flex()
                    .gap_1()
                    .child(providers)
                    .child(history)
                    .child(new_session)
                    .when(mode == ViewMode::Chat, |group| group.child(files_toggle)),
            ),
    )
}

fn get_subtitle(state: &AppState) -> String {
    state
        .session_settings()
        .map(|info| if info.project_name.is_empty() { info.model_id.clone() } else { info.project_name.clone() })
        .unwrap_or_default()
}

fn render_sidebar_toggle(app: &Entity<AppState>, is_visible: bool) -> impl IntoElement {
    let app = app.clone();
    Button::new("toggle-sidebar")
        .ghost()
        .small()
        .icon(IconName::PanelLeft)
        .tooltip(if is_visible { "Hide sidebar" } else { "Show sidebar" })
        .selected(is_visible)
        .on_click(move |_, _, cx| {
            app.update(cx, |app, cx| {
                let show = !app.show_sidebar();
                app.set_show_sidebar(show, cx)
            })
        })
}

fn render_mode_switch(app: &Entity<AppState>, mode: ViewMode) -> impl IntoElement {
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
}

fn render_titles(subtitle: String, palette: Palette) -> impl IntoElement {
    let titles = v_flex()
        .min_w_0()
        .child(div().text_sm().font_weight(gpui_kit::FontWeight::BOLD).child("Stynx"))
        .when(!subtitle.is_empty(), |titles| {
            titles.child(
                div().text_xs().text_color(palette.secondary).truncate().child(subtitle),
            )
        });
    h_flex().min_w_0().gap_2().child(render_mark(TITLE_MARK_SIZE)).child(titles)
}

fn render_status_pill(status: SharedString, is_streaming: bool, palette: Palette) -> impl IntoElement {
    let has_failed = status == "Init failed";
    h_flex()
        .gap_2()
        .h(px(28.))
        .px_4()
        .rounded_full()
        .bg(palette.hover)
        .map(|pill| {
            if is_streaming {
                pill.child(Spinner::new().xsmall().color(palette.secondary))
            } else {
                pill.child(
                    div()
                        .size(px(6.))
                        .rounded_full()
                        .bg(if has_failed { palette.red } else { palette.green }),
                )
            }
        })
        .child(div().text_xs().text_color(palette.secondary).child(status))
}

fn render_providers_button(app: &Entity<AppState>) -> impl IntoElement {
    let app = app.clone();
    Button::new("providers")
        .ghost()
        .small()
        .icon(IconName::Plug)
        .tooltip("AI providers")
        .on_click(move |_, window, cx| crate::ui::providers::open(OpenRequest { app: app.clone(), selected: None }, window, cx))
}

fn render_history_button(app: &Entity<AppState>, chat: &Entity<ChatState>, is_streaming: bool) -> impl IntoElement {
    let app = app.clone();
    let chat = chat.clone();
    Button::new("history")
        .ghost()
        .small()
        .icon(IconName::Clock)
        .tooltip("Recent sessions")
        .disabled(is_streaming)
        .dropdown_menu_with_anchor(gpui_kit::Anchor::TopRight, move |menu, _, cx| {
            let sessions = app.read(cx).sessions().to_vec();
            build_history_menu(menu, sessions, &chat)
        })
}

fn build_history_menu(menu: PopupMenu, sessions: Vec<SessionSummary>, chat: &Entity<ChatState>) -> PopupMenu {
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
}

fn render_new_session_button(chat: &Entity<ChatState>, is_streaming: bool) -> impl IntoElement {
    let chat = chat.clone();
    Button::new("new-session")
        .ghost()
        .small()
        .icon(IconName::SquarePen)
        .tooltip("New session")
        .disabled(is_streaming)
        .on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.start_new_session(cx)))
}

fn render_files_toggle(app: &Entity<AppState>, is_visible: bool) -> impl IntoElement {
    let app = app.clone();
    Button::new("toggle-files")
        .ghost()
        .small()
        .icon(IconName::PanelRight)
        .tooltip("Toggle file changes")
        .selected(is_visible)
        .on_click(move |_, _, cx| {
            app.update(cx, |app, cx| {
                let show = !app.show_files();
                app.set_show_files(show, cx)
            })
        })
}
