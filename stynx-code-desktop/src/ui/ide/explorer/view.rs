use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use super::badges::{get_badge_color, compute_git_badges};
use super::{Explorer, INDENT, ROW_HEIGHT};
use crate::state::ide::TabContent;
use crate::ui::TooltipText as _;
use crate::ui::theme;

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
        let ide = self.ide.clone();

        let header = h_flex()
            .gap_1()
            .pl_3()
            .pr_1()
            .h(px(36.))
            .border_b_1()
            .border_color(palette.separator)
            .child(div().flex_1().min_w_0().truncate().text_sm().font_weight(FontWeight::SEMIBOLD).child(root_name))
            .child({
                let ide = self.ide.clone();
                Button::new("explorer-new-file")
                    .ghost()
                    .xsmall()
                    .icon(IconName::FilePlus)
                    .tooltip("New File")
                    .on_click(move |_, window, cx| Self::create_entry(ide.clone(), String::new(), false, window, cx))
            })
            .child({
                let ide = self.ide.clone();
                Button::new("explorer-new-folder")
                    .ghost()
                    .xsmall()
                    .icon(IconName::FolderPlus)
                    .tooltip("New Folder")
                    .on_click(move |_, window, cx| Self::create_entry(ide.clone(), String::new(), true, window, cx))
            })
            .child(
                Button::new("explorer-refresh")
                    .ghost()
                    .xsmall()
                    .icon(IconName::RefreshCw)
                    .tooltip("Refresh")
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
            .child({
                let ide = self.ide.clone();
                Button::new("explorer-collapse")
                    .ghost()
                    .xsmall()
                    .icon(IconName::ListCollapse)
                    .tooltip("Collapse Folders")
                    .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.collapse_all(cx)))
            });

        let body = if rows.is_empty() {
            div()
                .flex_1()
                .p_3()
                .text_sm()
                .text_color(palette.secondary)
                .child(if has_root { "Empty folder" } else { "Opening workspace…" })
                .into_any_element()
        } else {
            let count = rows.len();
            uniform_list("explorer-rows", count, move |range, _, _| {
                let mono_hover = palette.hover;
                range
                    .filter_map(|index| rows.get(index).cloned())
                    .map(|row| {
                        let badge = badges.get(&row.path).copied();
                        let is_active = !row.is_dir && active.as_deref() == Some(row.path.as_str());
                        let click_ide = ide.clone();
                        let menu_ide = ide.clone();
                        let click_path = row.path.clone();
                        let menu_row = row.clone();
                        let is_dir = row.is_dir;
                        h_flex()
                            .id(SharedString::from(format!("tree-{}", row.path)))
                            .h(px(ROW_HEIGHT))
                            .gap_1()
                            .pl(px(8. + row.depth as f32 * INDENT))
                            .pr_2()
                            .cursor_pointer()
                            .when(is_active, |row| row.bg(palette.accent_soft))
                            .hover(move |style| style.bg(mono_hover))
                            .with_tooltip(row.path.clone())
                            .on_click(move |_, window, cx| {
                                let path = click_path.clone();
                                click_ide.update(cx, |ide, cx| {
                                    if is_dir {
                                        ide.toggle_dir(&path, cx);
                                    } else {
                                        ide.open_file(path, window, cx);
                                    }
                                });
                            })
                            .child(
                                div().w(px(12.)).when(row.is_dir, |chevron| {
                                    chevron.child(
                                        Icon::new(if row.open { IconName::ChevronDown } else { IconName::ChevronRight })
                                            .xsmall()
                                            .text_color(palette.tertiary),
                                    )
                                }),
                            )
                            .child(
                                Icon::new(match (row.is_dir, row.open) {
                                    (true, true) => IconName::FolderOpen,
                                    (true, false) => IconName::Folder,
                                    _ => IconName::File,
                                })
                                .xsmall()
                                .text_color(if row.is_dir { palette.accent } else { palette.secondary }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .when_some(badge.filter(|badge| *badge != '•'), |name, badge| {
                                        name.text_color(get_badge_color(badge, palette))
                                    })
                                    .child(row.name.clone()),
                            )
                            .when_some(badge, |item, badge| {
                                item.child(
                                    div()
                                        .text_xs()
                                        .text_color(get_badge_color(badge, palette))
                                        .child(if badge == '?' { "U".to_string() } else { badge.to_string() }),
                                )
                            })
                            .context_menu(move |menu, _, _| Self::build_row_menu(menu, &menu_ide, &menu_row))
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            })
            .track_scroll(&self.scroll)
            .flex_1()
            .py_1()
            .into_any_element()
        };

        v_flex()
            .size_full()
            .child(header)
            .child(body)
            .when(!message.is_empty(), |panel| {
                let ide = self.ide.clone();
                panel.child(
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
                        .child(message),
                )
            })
    }
}
