use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{IntoElement, ParentElement as _, SharedString, Styled as _, div, prelude::FluentBuilder as _};

use crate::state::app_state::{AppState, extract_last_component};
use crate::state::chat::{ChatState, RemoteAgent};
use crate::ui::brand::render_mark;
use crate::ui::theme::Palette;

const TITLE_MARK_SIZE: f32 = 26.;

pub(super) struct TitleText {
    pub subtitle: String,
    pub status: SharedString,
    pub is_remote: bool,
}

pub(super) fn build_title_text(state: &AppState, chat: &ChatState) -> TitleText {
    match chat.remote() {
        Some(agent) => TitleText {
            subtitle: format_remote_subtitle(agent),
            status: format_remote_status(chat.is_streaming()),
            is_remote: true,
        },
        None => TitleText { subtitle: get_subtitle(state), status: state.status().clone(), is_remote: false },
    }
}

fn format_remote_subtitle(agent: &RemoteAgent) -> String {
    format!("{} · {}", agent.machine, extract_last_component(&agent.workspace))
}

fn format_remote_status(is_streaming: bool) -> SharedString {
    if is_streaming { "Working…".into() } else { "Ready".into() }
}

fn get_subtitle(state: &AppState) -> String {
    state
        .session_settings()
        .map(|settings| {
            if settings.project_name.is_empty() { settings.model_id.clone() } else { settings.project_name.clone() }
        })
        .unwrap_or_default()
}

pub(super) fn render_titles(subtitle: String, palette: Palette) -> impl IntoElement {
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
