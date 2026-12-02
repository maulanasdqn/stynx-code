use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::{
    AnyElement, Context, Hsla, IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, div, prelude::FluentBuilder as _, px,
};
use stynx_remote::{AgentState, AgentSummary, MachineStatus, Platform, STYNX_VERSION};

use super::{MachineRow, MachineState, MachinesView};
use crate::state::remote::MachineChoice;
use crate::ui::TooltipText as _;
use crate::ui::theme::Palette;

const DOT_SIZE: f32 = 7.;
const LOCAL_NAME: &str = "This computer";

const CONNECTING: &str = "Connecting…";
const UNREACHABLE: &str = "Unreachable";

pub(super) enum RowLink {
    Absent,
    Connecting,
    Ready,
    Failed { error: String },
    Outdated { error: String },
}

pub(super) struct RowFlags {
    pub palette: Palette,
    pub is_selected: bool,
    pub activity: Option<String>,
    pub link: RowLink,
}

pub(super) struct RowLook {
    pub subtitle: String,
    pub tooltip: String,
    dot: Hsla,
}

pub(super) fn render_local_machine(look: (Palette, bool), cx: &mut Context<MachinesView>) -> impl IntoElement {
    let (palette, is_selected) = look;
    let platform = Platform::find_local().map_or("Unknown platform", Platform::label);
    let look = RowLook {
        subtitle: format!("{platform} · stynx {STYNX_VERSION}"),
        tooltip: "The machine that runs this app.".into(),
        dot: palette.green,
    };
    render_shell("machine-local", IconName::Monitor, palette)
        .when(is_selected, |row| row.bg(palette.hover))
        .on_click(cx.listener(|this, _, _, cx| this.select(MachineChoice::Local, cx)))
        .with_tooltip(look.tooltip.clone())
        .child(render_titles(LOCAL_NAME, &look.subtitle, palette))
        .child(render_dot(look.dot))
}

pub(super) fn render_machine(row: &MachineRow, flags: RowFlags, cx: &mut Context<MachinesView>) -> AnyElement {
    let RowFlags { palette, is_selected, activity, link } = flags;
    let alias = row.host.alias.clone();
    let mut look = build_look(row, palette);
    let is_outdated = matches!(link, RowLink::Outdated { .. });
    apply_link(&mut look, (link, activity), palette);
    let choice = MachineChoice::Remote(alias.clone());
    render_shell(SharedString::from(format!("machine-{alias}")), IconName::Server, palette)
        .when(is_selected, |row| row.bg(palette.hover))
        .on_click(cx.listener(move |this, _, _, cx| this.select(choice.clone(), cx)))
        .with_tooltip(look.tooltip.clone())
        .child(render_titles(&alias, &look.subtitle, palette))
        .child(render_action((row, is_outdated), alias.clone(), cx).unwrap_or_else(|| render_dot(look.dot).into_any_element()))
        .into_any_element()
}

pub(super) fn apply_link(look: &mut RowLook, link: (RowLink, Option<String>), palette: Palette) {
    match link {
        (RowLink::Absent, _) => {}
        (RowLink::Ready, activity) => look.subtitle = activity.unwrap_or_else(|| look.subtitle.clone()),
        (RowLink::Connecting, _) => {
            look.subtitle = CONNECTING.to_string();
            look.dot = palette.quaternary;
        }
        (RowLink::Failed { error }, _) => {
            look.subtitle = UNREACHABLE.to_string();
            look.tooltip = format!("{}\n{error}\nStynx connects again soon.", look.tooltip);
            look.dot = palette.quaternary;
        }
        (RowLink::Outdated { error }, _) => {
            look.subtitle.push_str(", update ready");
            look.tooltip = format!("{}\n{error}", look.tooltip);
            look.dot = palette.orange;
        }
    }
}

pub(super) fn build_look(row: &MachineRow, palette: Palette) -> RowLook {
    let address = row.host.address();
    let (subtitle, dot) = match &row.state {
        MachineState::Waiting => (CONNECTING.to_string(), palette.quaternary),
        MachineState::Installing => ("Installing stynx…".to_string(), palette.accent),
        MachineState::Unreachable(_) => (UNREACHABLE.to_string(), palette.quaternary),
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

fn render_action(target: (&MachineRow, bool), alias: String, cx: &mut Context<MachinesView>) -> Option<AnyElement> {
    let (row, is_outdated) = target;
    let label = match &row.state {
        MachineState::Installing => return Some(Spinner::new().xsmall().into_any_element()),
        MachineState::Online(status) if status.version.is_none() => "Install",
        MachineState::Online(status) if !status.is_current() || is_outdated => "Update",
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

pub(super) fn format_activity(agents: &[AgentSummary]) -> Option<String> {
    let count = |state: AgentState| agents.iter().filter(|agent| agent.state == state).count();
    let (waiting, working) = (count(AgentState::Waiting), count(AgentState::Working));
    let mut parts = Vec::new();
    if waiting > 0 {
        parts.push(format!("{} {}", format_agents(waiting), if waiting == 1 { "needs you" } else { "need you" }));
    }
    if working > 0 {
        parts.push(format!("{} working", format_agents(working)));
    }
    if parts.is_empty() && !agents.is_empty() {
        parts.push(format!("{} idle", format_agents(agents.len())));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

fn format_agents(count: usize) -> String {
    if count == 1 { "1 agent".to_string() } else { format!("{count} agents") }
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
    super::super::render_row(id, palette).items_center().child(tile)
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
