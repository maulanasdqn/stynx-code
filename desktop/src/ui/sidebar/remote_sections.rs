use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};

use stynx_remote::WorkspaceSummary;

use super::branch_label::render_branch;
use super::{SidebarView, add_workspace, render_empty_note, render_row, render_section};
use crate::state::app_state::extract_last_component;
use crate::state::remote::LinkState;
use crate::ui::TooltipText as _;
use crate::ui::theme::Palette;

impl SidebarView {
    pub(super) fn render_remote_workspaces(&self, machine: &str, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let remote = self.remote.read(cx);
        let note = match remote.find_link_state(machine) {
            Some(LinkState::Connected(_)) => None,
            Some(LinkState::Failed(error)) => {
                Some(format!("Could not connect. {}. Stynx connects again soon.", error.trim_end_matches('.')))
            }
            Some(LinkState::Outdated(error)) => Some(format!("Could not connect. {error}")),
            _ => Some("Connecting…".to_string()),
        };
        let selected = remote.find_selected_workspace(machine).map(str::to_string);
        let rows: Vec<_> = remote
            .list_workspaces(machine)
            .iter()
            .map(|summary| {
                let is_selected = selected.as_deref() == Some(summary.path.as_str());
                self.render_remote_workspace((machine, summary), is_selected, palette)
            })
            .collect();
        let section = render_section("Workspace", palette);
        if let Some(note) = note {
            return section.child(div().px_2().py_1().text_xs().text_color(palette.tertiary).child(note)).into_any_element();
        }
        section.children(rows).child(self.render_remote_add(machine, palette)).into_any_element()
    }

    fn render_remote_workspace(&self, target: (&str, &WorkspaceSummary), is_selected: bool, palette: Palette) -> AnyElement {
        let (machine, summary) = target;
        let path = summary.path.as_str();
        let remote = self.remote.clone();
        let (open_machine, open_path) = (machine.to_string(), path.to_string());
        let (menu_machine, menu_path) = (machine.to_string(), path.to_string());
        let menu_remote = self.remote.clone();
        render_row(SharedString::from(format!("remote-ws-{machine}-{path}")), palette)
            .with_tooltip(path.to_string())
            .when(is_selected, |row| row.bg(palette.hover))
            .on_click(move |_, _, cx| {
                let path = open_path.clone();
                remote.update(cx, |remote, cx| remote.select_workspace(&open_machine, path, cx));
            })
            .child(
                Icon::new(if is_selected { IconName::FolderOpen } else { IconName::Folder })
                    .small()
                    .text_color(if is_selected { palette.accent } else { palette.secondary }),
            )
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .when(is_selected, |name| name.font_weight(FontWeight::SEMIBOLD))
                    .child(extract_last_component(path).to_string()),
            )
            .when_some(summary.branch.as_deref(), |row, branch| row.child(render_branch(branch, palette)))
            .context_menu(move |menu, _, _| {
                let (remote, machine, path) = (menu_remote.clone(), menu_machine.clone(), menu_path.clone());
                menu.item(PopupMenuItem::new("Remove from list").on_click(move |_, _, cx| {
                    remote.update(cx, |remote, cx| remote.remove_workspace(&machine, path.clone(), cx));
                }))
            })
            .into_any_element()
    }

    fn render_remote_add(&self, machine: &str, palette: Palette) -> AnyElement {
        let remote = self.remote.clone();
        let machine = machine.to_string();
        render_row(SharedString::from(format!("remote-ws-add-{machine}")), palette)
            .on_click(move |_, window, cx| add_workspace::open_add_workspace(remote.clone(), machine.clone(), window, cx))
            .child(Icon::new(IconName::FolderPlus).small().text_color(palette.accent))
            .child("Add workspace")
            .into_any_element()
    }

    pub(super) fn render_remote_agents(&self, machine: &str, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let remote = self.remote.read(cx);
        let Some(workspace) = remote.find_selected_workspace(machine).map(str::to_string) else {
            return div().into_any_element();
        };
        let agents = remote.list_workspace_agents(machine, &workspace);
        let rows: Vec<_> = agents.iter().map(|agent| self.render_remote_agent((machine, agent), palette, cx)).collect();
        let new_remote = self.remote.clone();
        let new_machine = machine.to_string();
        let new_row = render_row(SharedString::from(format!("remote-agent-new-{machine}")), palette)
            .on_click(move |_, _, cx| new_remote.update(cx, |remote, cx| remote.start_new_agent(&new_machine, cx)))
            .child(Icon::new(IconName::MessageSquarePlus).small().text_color(palette.accent))
            .child("New agent");
        render_section("Agents", palette)
            .child(new_row)
            .children(rows)
            .when(agents.is_empty(), |section| section.child(render_empty_note("No agents in this folder", palette)))
            .into_any_element()
    }
}
