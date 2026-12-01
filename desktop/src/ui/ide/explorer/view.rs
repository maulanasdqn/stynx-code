mod tree;

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::Explorer;
use super::badges::compute_git_badges;
use crate::state::ide::TabContent;
use crate::ui::TooltipText as _;
use crate::ui::theme::{self, Palette};
use tree::TreeRows;

impl Render for Explorer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let ide_state = self.ide.read(cx);
        let root_name = ide_state
            .root_path()
            .and_then(|path| path.file_name().map(|name| name.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Workspace".into());
        let has_root = ide_state.root().is_some();
        let message = ide_state.message().clone();
        let active = ide_state
            .active_tab()
            .filter(|tab| matches!(tab.content, TabContent::Text(_) | TabContent::Binary | TabContent::Large))
            .map(|tab| tab.path.clone());
        let badges = Rc::new(compute_git_badges(ide_state.git()));
        let rows = Rc::new(self.flatten_tree(cx));

        let header = self.render_header(root_name, cx);

        let body = if rows.is_empty() {
            render_empty_tree(has_root, palette)
        } else {
            self.render_tree(TreeRows { rows, badges, active, palette })
        };

        v_flex()
            .size_full()
            .child(header)
            .child(body)
            .when(!message.is_empty(), |panel| panel.child(self.render_message(message, palette)))
    }
}

impl Explorer {
    fn render_header(&self, root_name: String, cx: &Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        h_flex()
            .gap_1()
            .pl_3()
            .pr_1()
            .h(px(36.))
            .border_b_1()
            .border_color(palette.separator)
            .child(div().flex_1().min_w_0().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).child(root_name))
            .child(self.render_new_file_button())
            .child(self.render_new_folder_button())
            .child(Self::render_refresh_button(cx))
            .child(self.render_collapse_button())
    }

    fn render_new_file_button(&self) -> impl IntoElement {
        let ide = self.ide.clone();
        Button::new("explorer-new-file")
            .ghost()
            .xsmall()
            .icon(IconName::FilePlus)
            .tooltip("New File")
            .on_click(move |_, window, cx| Self::create_entry(ide.clone(), String::new(), false, window, cx))
    }

    fn render_new_folder_button(&self) -> impl IntoElement {
        let ide = self.ide.clone();
        Button::new("explorer-new-folder")
            .ghost()
            .xsmall()
            .icon(IconName::FolderPlus)
            .tooltip("New Folder")
            .on_click(move |_, window, cx| Self::create_entry(ide.clone(), String::new(), true, window, cx))
    }

    fn render_refresh_button(cx: &Context<Self>) -> impl IntoElement {
        Button::new("explorer-refresh")
            .ghost()
            .xsmall()
            .icon(IconName::RefreshCw)
            .tooltip("Refresh")
            .on_click(cx.listener(|this, _, _, cx| this.refresh(cx)))
    }

    fn render_collapse_button(&self) -> impl IntoElement {
        let ide = self.ide.clone();
        Button::new("explorer-collapse")
            .ghost()
            .xsmall()
            .icon(IconName::ListCollapse)
            .tooltip("Collapse Folders")
            .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.collapse_all(cx)))
    }

    fn render_message(&self, message: SharedString, palette: Palette) -> impl IntoElement {
        let ide = self.ide.clone();
        div()
            .id("explorer-message")
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(palette.separator)
            .text_xs()
            .text_color(palette.secondary)
            .truncate()
            .cursor_pointer()
            .with_tooltip(message.clone())
            .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_message("", cx)))
            .child(message)
    }
}

fn render_empty_tree(has_root: bool, palette: Palette) -> AnyElement {
    div()
        .flex_1()
        .p_3()
        .text_sm()
        .text_color(palette.secondary)
        .child(if has_root { "Empty folder" } else { "Opening workspace…" })
        .into_any_element()
}
