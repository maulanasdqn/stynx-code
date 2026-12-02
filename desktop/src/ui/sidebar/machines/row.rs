use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::{AnyElement, Context, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use stynx_remote::{MachineStatus, Platform, STYNX_VERSION};

use super::{MachineRow, MachineState, MachinesView};
use crate::ui::TooltipText as _;
use crate::ui::theme::Palette;

const DOT_SIZE: f32 = 7.;
const LOCAL_NAME: &str = "This computer";

struct RowLook {
    subtitle: String,
    tooltip: String,
    dot: Hsla,
}

pub(super) fn render_local_machine(palette: Palette) -> impl IntoElement {
    let platform = Platform::find_local().map_or("Unknown platform", Platform::label);
    let look = RowLook {
        subtitle: format!("{platform} · stynx {STYNX_VERSION}"),
        tooltip: "The machine that runs this app.".into(),
        dot: palette.green,
    };
    render_shell("machine-local", IconName::Monitor, palette)
        .with_tooltip(look.tooltip.clone())
        .child(render_titles(LOCAL_NAME, &look.subtitle, palette))
        .child(render_dot(look.dot))
}

pub(super) fn render_machine(row: &MachineRow, palette: Palette, cx: &mut Context<MachinesView>) -> AnyElement {
    let alias = row.host.alias.clone();
    let look = build_look(row, palette);
    render_shell(SharedString::from(format!("machine-{alias}")), IconName::Server, palette)
        .with_tooltip(look.tooltip.clone())
        .child(render_titles(&alias, &look.subtitle, palette))
        .child(render_action(row, alias.clone(), cx).unwrap_or_else(|| render_dot(look.dot).into_any_element()))
        .into_any_element()
}

fn build_look(row: &MachineRow, palette: Palette) -> RowLook {
    let address = row.host.address();
    let (subtitle, dot) = match &row.state {
        MachineState::Waiting => ("Connecting…".to_string(), palette.quaternary),
        MachineState::Installing => ("Installing stynx…".to_string(), palette.accent),
        MachineState::Unreachable(_) => ("Unreachable".to_string(), palette.quaternary),
        MachineState::InstallFailed(_) => ("The install failed".to_string(), palette.red),
        MachineState::Online(status) => format_online(status, palette),
    };
    let tooltip = match &row.state {
        MachineState::Unreachable(error) | MachineState::InstallFailed(error) => format!("{address}\n{error}"),
        _ => address,
    };
    RowLook { subtitle, tooltip, dot }
}

fn format_online(status: &MachineStatus, palette: Palette) -> (String, Hsla) {
    let platform = status.platform.label();
    match status.version.as_deref() {
        Some(version) if status.is_current() => (format!("{platform} · stynx {version}"), palette.green),
        Some(version) => (format!("{platform} · stynx {version}, update ready"), palette.orange),
        None => (format!("{platform} · no stynx"), palette.orange),
    }
}

fn render_action(row: &MachineRow, alias: String, cx: &mut Context<MachinesView>) -> Option<AnyElement> {
    let label = match &row.state {
        MachineState::Installing => return Some(Spinner::new().xsmall().into_any_element()),
        MachineState::Online(status) if status.version.is_none() => "Install",
        MachineState::Online(status) if !status.is_current() => "Update",
        MachineState::InstallFailed(_) => "Retry",
        _ => return None,
    };
    let button = Button::new(SharedString::from(format!("machine-install-{alias}")))
        .xsmall()
        .outline()
        .label(label)
        .on_click(cx.listener(move |this, _, _, cx| this.install_on(alias.clone(), cx)));
    Some(button.into_any_element())
}

fn render_shell(id: impl Into<gpui_kit::ElementId>, icon: IconName, palette: Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
    let tile = div()
        .size(px(26.))
        .flex_shrink_0()
        .rounded(px(7.))
        .bg(palette.panel)
        .border_1()
        .border_color(palette.panel_edge)
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).small().text_color(palette.secondary));
    super::super::render_row(id, palette).cursor_default().items_center().child(tile)
}

fn render_titles(name: &str, subtitle: &str, palette: Palette) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .child(div().truncate().child(name.to_string()))
        .child(div().text_xs().text_color(palette.secondary).truncate().child(subtitle.to_string()))
}

fn render_dot(color: Hsla) -> impl IntoElement {
    div().size(px(DOT_SIZE)).flex_shrink_0().rounded_full().bg(color)
}
