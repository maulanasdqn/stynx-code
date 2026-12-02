use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::{AnyElement, IntoElement, ParentElement as _, Styled as _, div};

use crate::state::remote::LinkState;
use crate::ui::theme::Palette;

pub fn render_placeholder(machine: &str, link: Option<&LinkState>, palette: Palette) -> AnyElement {
    let (title, note) = match link {
        Some(LinkState::Connected(_)) => (
            format!("No workspace on {machine}"),
            "Add a workspace in the sidebar. Then send a message to start an agent there.".to_string(),
        ),
        Some(LinkState::Failed(error) | LinkState::Outdated(error)) => (format!("Could not connect to {machine}"), error.clone()),
        _ => (format!("Connecting to {machine}…"), "stynx opens an SSH connection to the machine.".to_string()),
    };
    v_flex()
        .flex_1()
        .size_full()
        .items_center()
        .justify_center()
        .gap_2()
        .px_8()
        .bg(palette.text_bg)
        .child(Icon::new(IconName::Server).large().text_color(palette.secondary))
        .child(div().text_lg().child(title))
        .child(div().text_sm().text_color(palette.secondary).text_center().child(note))
        .into_any_element()
}
