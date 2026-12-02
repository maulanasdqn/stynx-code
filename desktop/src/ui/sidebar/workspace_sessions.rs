use gpui_kit::assets::IconName;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::domain::models::SessionSummary;
use crate::state::app_state::{AppState, extract_last_component};
use crate::state::chat::ChatState;
use crate::ui::TooltipText as _;
use crate::ui::dialogs::confirm_destructive;
use crate::ui::theme::Palette;

use super::branch_label::render_branch;
use super::{SidebarView, render_empty_note, render_row, render_section};

impl SidebarView {
    pub(super) fn render_workspaces(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let current = app.workspace_path().map(str::to_string);
        let recents = app.recent_workspaces().to_vec();
        let branches = self.branches.read(cx);
        let rows = recents.into_iter().map(|path| {
            let is_current = current.as_deref() == Some(path.as_str());
            let branch = branches.find_branch(&path).map(str::to_string);
            let open = {
                let app = self.app.clone();
                let path = path.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                    app.update(cx, |app, cx| app.open_workspace(Some(path.clone()), None, cx))
                }
            };
            render_row(SharedString::from(format!("ws-{path}")), palette)
                .with_tooltip(if is_current { format!("{path} · running") } else { path.clone() })
                .on_click(open)
                .child(
                    Icon::new(if is_current { IconName::FolderOpen } else { IconName::Folder })
                        .small()
                        .text_color(if is_current { palette.accent } else { palette.secondary }),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .when(is_current, |name| name.font_weight(gpui_kit::FontWeight::SEMIBOLD))
                        .child(extract_last_component(&path).to_string()),
                )
                .when_some(branch, |row, branch| row.child(render_branch(&branch, palette)))
                .when(is_current, |row| row.child(div().size(px(6.)).rounded_full().bg(palette.green)))
                .context_menu(build_workspace_menu(self.app.clone(), path.clone()))
                .into_any_element()
        });
        let add = self.render_add_workspace(palette);
        render_section("Workspace", palette).children(rows).child(add)
    }

    fn render_add_workspace(&self, palette: Palette) -> impl IntoElement {
        let app = self.app.clone();
        render_row("ws-add", palette)
            .on_click(move |_, _, cx| app.update(cx, |app, cx| app.pick_workspace(cx)))
            .child(Icon::new(IconName::FolderPlus).small().text_color(palette.accent))
            .child("Add workspace")
    }

    pub(super) fn render_sessions(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let streaming = self.chat.read(cx).is_streaming();
        let sessions = self.app.read(cx).sessions().to_vec();
        let new = {
            let chat = self.chat.clone();
            render_row("session-new", palette)
                .when(!streaming, |row| {
                    row.on_click(move |_, _, cx| chat.update(cx, |chat, cx| chat.start_new_session(cx)))
                })
                .when(streaming, |row| row.opacity(0.5))
                .child(Icon::new(IconName::MessageSquarePlus).small().text_color(palette.accent))
                .child("New conversation")
        };
        let rows = sessions.iter().map(|summary| self.render_session_row(summary, palette));
        render_section("Sessions", palette)
            .child(new)
            .children(rows)
            .when(sessions.is_empty(), |section| section.child(render_empty_note("No saved sessions", palette)))
    }

    fn render_session_row(&self, summary: &SessionSummary, palette: Palette) -> AnyElement {
        let open_chat = self.chat.clone();
        let open_id = summary.id.clone();
        let title = if summary.title.is_empty() { "Untitled".to_string() } else { summary.title.clone() };
        render_row(SharedString::from(format!("session-{}", summary.id)), palette)
            .on_click(move |_, _, cx| {
                let id = open_id.clone();
                open_chat.update(cx, |chat, cx| chat.open_session(id, cx))
            })
            .child(Icon::new(IconName::MessagesSquare).small().text_color(palette.secondary))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(title))
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette.secondary)
                            .child(format!("{} messages", summary.message_count)),
                    ),
            )
            .context_menu(build_session_menu(self.chat.clone(), self.app.clone(), summary.id.clone()))
            .into_any_element()
    }
}

fn build_workspace_menu(
    app: Entity<AppState>,
    path: String,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| {
        let open_app = app.clone();
        let open_path = path.clone();
        let remove_app = app.clone();
        let remove_path = path.clone();
        menu.item(PopupMenuItem::new("Open").on_click(move |_, _, cx| {
            open_app.update(cx, |app, cx| app.open_workspace(Some(open_path.clone()), None, cx))
        }))
        .item(PopupMenuItem::new("Remove from list").on_click(move |_, window, cx| {
            let app = remove_app.clone();
            let path = remove_path.clone();
            confirm_destructive(
                window,
                cx,
                &format!("Remove \"{}\" from workspace list?", extract_last_component(&path)),
                "This only removes it from the list. The folder on disk is not deleted.",
                "Remove",
                move |cx| app.update(cx, |app, cx| app.remove_recent_workspace(&path, cx)),
            );
        }))
    }
}

fn build_session_menu(
    chat: Entity<ChatState>,
    app: Entity<AppState>,
    id: String,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| {
        let open_chat = chat.clone();
        let open_id = id.clone();
        let delete_app = app.clone();
        let delete_id = id.clone();
        menu.item(PopupMenuItem::new("Open").on_click(move |_, _, cx| {
            let id = open_id.clone();
            open_chat.update(cx, |chat, cx| chat.open_session(id, cx))
        }))
        .item(PopupMenuItem::new("Delete").danger().on_click(move |_, _, cx| {
            let id = delete_id.clone();
            delete_app.update(cx, |app, cx| app.delete_session(id, cx))
        }))
    }
}
