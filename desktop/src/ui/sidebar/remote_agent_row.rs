use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::{
    AnyElement, Context, Hsla, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use stynx_remote::{AgentState, AgentSummary};

use super::{SidebarView, render_row};
use crate::ui::dialogs::confirm_destructive;
use crate::ui::theme::Palette;

const DOT_SIZE: f32 = 7.;
const DOT_MARGIN: f32 = 3.;

impl SidebarView {
    pub(super) fn render_remote_agent(
        &self,
        target: (&str, &AgentSummary),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (machine, agent) = target;
        let is_open = self.remote.read(cx).is_open(machine, &agent.id);
        let title = if agent.title.is_empty() { "New agent".to_string() } else { agent.title.clone() };
        let (open_remote, open_machine, open_agent) =
            (self.remote.clone(), machine.to_string(), agent.clone());
        render_row(SharedString::from(format!("remote-agent-{machine}-{}", agent.id)), palette)
            .when(is_open, |row| row.bg(palette.hover))
            .on_click(move |_, _, cx| {
                let (machine, agent) = (open_machine.clone(), open_agent.clone());
                open_remote.update(cx, |remote, cx| remote.open_agent(machine, agent, cx));
            })
            .child(render_state(agent.state, palette))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(title))
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette.secondary)
                            .truncate()
                            .child(format_subtitle(agent)),
                    ),
            )
            .context_menu(self.build_agent_menu(machine, &agent.id))
            .into_any_element()
    }

    fn build_agent_menu(
        &self,
        machine: &str,
        agent_id: &str,
    ) -> impl Fn(
        gpui_kit::component::menu::PopupMenu,
        &mut gpui_kit::Window,
        &mut Context<gpui_kit::component::menu::PopupMenu>,
    ) -> gpui_kit::component::menu::PopupMenu
    + 'static {
        let (remote, machine, agent_id) = (self.remote.clone(), machine.to_string(), agent_id.to_string());
        move |menu, _, _| {
            let (remote, machine, agent_id) = (remote.clone(), machine.clone(), agent_id.clone());
            menu.item(PopupMenuItem::new("Close agent").danger().on_click(move |_, window, cx| {
                let (remote, machine, agent_id) = (remote.clone(), machine.clone(), agent_id.clone());
                confirm_destructive(
                    window,
                    cx,
                    "Close this agent?",
                    "The agent stops on the machine, and its conversation goes away.",
                    "Close agent",
                    move |cx| remote.update(cx, |remote, cx| remote.close_agent(&machine, agent_id, cx)),
                );
            }))
        }
    }
}

fn format_subtitle(agent: &AgentSummary) -> String {
    let state = match agent.state {
        AgentState::Starting => "starting",
        AgentState::Idle => "idle",
        AgentState::Working => "working",
        AgentState::Waiting => "needs you",
        AgentState::Stopped => "stopped",
    };
    let branch = agent.branch.as_deref().map(|branch| format!(" · {branch}")).unwrap_or_default();
    format!("{state}{branch}")
}

fn render_state(state: AgentState, palette: Palette) -> AnyElement {
    let color: Hsla = match state {
        AgentState::Working => {
            return Spinner::new().xsmall().color(palette.accent).into_any_element();
        }
        AgentState::Idle => palette.green,
        AgentState::Waiting => palette.orange,
        AgentState::Starting => palette.quaternary,
        AgentState::Stopped => palette.red,
    };
    div()
        .size(px(DOT_SIZE))
        .mx(px(DOT_MARGIN))
        .flex_shrink_0()
        .rounded_full()
        .bg(color)
        .into_any_element()
}
