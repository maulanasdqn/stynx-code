use gpui_kit::assets::IconName;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::{
    Context, IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::state::app_state::extract_last_component;
use crate::ui::TooltipText as _;
use crate::ui::dialogs::confirm_destructive;
use crate::ui::theme::Palette;

use super::{SidebarView, render_empty_note, render_row, render_section};

impl SidebarView {
    pub(super) fn render_workspaces(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let current = app.workspace_path().map(str::to_string);
        let recents = app.recent_workspaces().to_vec();
        let rows = recents.into_iter().map(|path| {
            let is_current = current.as_deref() == Some(path.as_str());
            let open = {
                let app = self.app.clone();
                let path = path.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                    app.update(cx, |app, cx| app.open_workspace(Some(path.clone()), None, cx))
                }
            };
            let menu_app = self.app.clone();
            let menu_path = path.clone();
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
                .when(is_current, |row| row.child(div().size(px(6.)).rounded_full().bg(palette.green)))
                .context_menu(move |menu, _, _| {
                    let open_app = menu_app.clone();
                    let open_path = menu_path.clone();
                    let remove_app = menu_app.clone();
                    let remove_path = menu_path.clone();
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
                })
                .into_any_element()
        });
        let add = {
            let app = self.app.clone();
            render_row("ws-add", palette)
                .on_click(move |_, _, cx| app.update(cx, |app, cx| app.pick_workspace(cx)))
                .child(Icon::new(IconName::FolderPlus).small().text_color(palette.accent))
                .child("Add workspace")
        };
        render_section("Workspace", palette).children(rows).child(add)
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
        let rows = sessions.iter().map(|summary| {
            let open_chat = self.chat.clone();
            let open_id = summary.id.clone();
            let menu_chat = self.chat.clone();
            let menu_app = self.app.clone();
            let menu_id = summary.id.clone();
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
                .context_menu(move |menu, _, _| {
                    let open_chat = menu_chat.clone();
                    let open_id = menu_id.clone();
                    let delete_app = menu_app.clone();
                    let delete_id = menu_id.clone();
                    menu.item(PopupMenuItem::new("Open").on_click(move |_, _, cx| {
                        let id = open_id.clone();
                        open_chat.update(cx, |chat, cx| chat.open_session(id, cx))
                    }))
                    .item(PopupMenuItem::new("Delete").danger().on_click(move |_, _, cx| {
                        let id = delete_id.clone();
                        delete_app.update(cx, |app, cx| app.delete_session(id, cx))
                    }))
                })
                .into_any_element()
        });
        render_section("Sessions", palette)
            .child(new)
            .children(rows)
            .when(sessions.is_empty(), |section| section.child(render_empty_note("No saved sessions", palette)))
    }
}
