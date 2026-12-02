use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use stynx_remote::TerminalSummary;

use super::{RemoteTerminalPanel, TerminalKey};
use crate::state::remote::TerminalTarget;
use crate::ui::ide::terminal::{TabLook, render_terminal_tab};
use crate::ui::theme::{self, Palette};

const HEADER_HEIGHT: f32 = 34.;

impl RemoteTerminalPanel {
    fn render_tabs(&self, target: &TerminalTarget, terminals: &[TerminalSummary], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let palette = *theme::get_palette(cx);
        let active = self.find_active_id(target, terminals);
        terminals
            .iter()
            .enumerate()
            .map(|(index, terminal)| {
                let id = terminal.id;
                let key = TerminalKey { machine: target.machine.clone(), id };
                let view = self.tabs.get(&key).map(|tab| tab.view.read(cx));
                let look = TabLook {
                    key: format!("{}-{id}", target.machine).into(),
                    label: format!("{} {}", terminal.shell, index + 1),
                    title: view.and_then(|view| view.title().map(str::to_string)),
                    is_active: active == Some(id),
                    is_exited: view.is_some_and(|view| view.exited()),
                    palette,
                };
                render_terminal_tab(
                    look,
                    cx.listener(move |panel, _, window, cx| panel.select(id, window, cx)),
                    cx.listener(move |panel, _, _, cx| panel.close(id, cx)),
                )
                .into_any_element()
            })
            .collect()
    }

    fn render_header(&self, tabs: Vec<AnyElement>, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .h(px(HEADER_HEIGHT))
            .flex_shrink_0()
            .gap_2()
            .pl(px(14.))
            .pr_2()
            .child(div().text_xs().font_weight(FontWeight::BOLD).text_color(palette.secondary).child("TERMINAL"))
            .child(h_flex().id("remote-terminal-tabs").min_w_0().gap_1().overflow_x_scroll().children(tabs))
            .child(div().flex_1())
            .child(
                Button::new("remote-terminal-new")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .loading(self.is_opening)
                    .tooltip("New Terminal")
                    .on_click(cx.listener(|panel, _, window, cx| panel.open_new(window, cx))),
            )
            .child(
                Button::new("remote-terminal-hide")
                    .ghost()
                    .small()
                    .icon(IconName::ChevronDown)
                    .tooltip("Hide Panel (⌘`)")
                    .on_click(cx.listener(|panel, _, _, cx| panel.hide(cx))),
            )
    }

    fn render_empty(target: &TerminalTarget, palette: Palette) -> AnyElement {
        let folder = target.workspace.rsplit('/').next().unwrap_or(&target.workspace).to_string();
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(palette.secondary)
            .child(format!("No terminals in {folder} on {}. Click + to open one.", target.machine))
            .into_any_element()
    }
}

fn render_unready(machine: Option<&str>, palette: Palette) -> AnyElement {
    let note = machine.map_or_else(
        || "Select a machine to open a terminal.".to_string(),
        |machine| format!("Connect to {machine} and select a workspace there to open a terminal."),
    );
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .text_sm()
        .text_color(palette.secondary)
        .child(note)
        .into_any_element()
}

impl Render for RemoteTerminalPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let Some((target, terminals)) = self.find_terminals(cx) else {
            let machine = self.remote.read(cx).selected().remote_name().map(str::to_string);
            return render_unready(machine.as_deref(), palette);
        };
        let tabs = self.render_tabs(&target, &terminals, cx);
        let active = self.find_active_id(&target, &terminals).and_then(|id| {
            self.ensure_view(TerminalKey { machine: target.machine.clone(), id }, window, cx)
        });
        let body = match active {
            Some(view) => view.into_any_element(),
            None if terminals.is_empty() => Self::render_empty(&target, palette),
            None => div().into_any_element(),
        };
        v_flex()
            .size_full()
            .min_h_0()
            .child(self.render_header(tabs, palette, cx))
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
