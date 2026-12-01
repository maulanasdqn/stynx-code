use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, uniform_list,
};

use super::super::badges::get_badge_color;
use super::super::{Explorer, INDENT, ROW_HEIGHT, Row};
use crate::state::ide::IdeState;
use crate::ui::TooltipText as _;
use crate::ui::theme::Palette;

pub(super) struct TreeRows {
    pub(super) rows: Rc<Vec<Row>>,
    pub(super) badges: Rc<HashMap<String, char>>,
    pub(super) active: Option<String>,
    pub(super) palette: Palette,
}

struct TreeRow {
    row: Row,
    badge: Option<char>,
    is_active: bool,
}

impl Explorer {
    pub(super) fn render_tree(&self, tree: TreeRows) -> AnyElement {
        let TreeRows { rows, badges, active, palette } = tree;
        let ide = self.ide.clone();
        let count = rows.len();
        uniform_list("explorer-rows", count, move |range, _, _| {
            range
                .filter_map(|index| rows.get(index).cloned())
                .map(|row| {
                    let badge = badges.get(&row.path).copied();
                    let is_active = !row.is_dir && active.as_deref() == Some(row.path.as_str());
                    render_tree_row(TreeRow { row, badge, is_active }, &ide, palette)
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .flex_1()
        .py_1()
        .into_any_element()
    }
}

fn render_tree_row(tree_row: TreeRow, ide: &Entity<IdeState>, palette: Palette) -> AnyElement {
    let TreeRow { row, badge, is_active } = tree_row;
    let mono_hover = palette.hover;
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
        .child(render_chevron(&row, palette))
        .child(render_row_icon(&row, palette))
        .child(render_row_name(&row, badge, palette))
        .when_some(badge, |item, badge| item.child(render_badge(badge, palette)))
        .context_menu(move |menu, _, _| Explorer::build_row_menu(menu, &menu_ide, &menu_row))
        .into_any_element()
}

fn render_chevron(row: &Row, palette: Palette) -> impl IntoElement {
    div().w(px(12.)).when(row.is_dir, |chevron| {
        chevron.child(
            Icon::new(if row.open { IconName::ChevronDown } else { IconName::ChevronRight })
                .xsmall()
                .text_color(palette.tertiary),
        )
    })
}

fn render_row_icon(row: &Row, palette: Palette) -> impl IntoElement {
    Icon::new(match (row.is_dir, row.open) {
        (true, true) => IconName::FolderOpen,
        (true, false) => IconName::Folder,
        _ => IconName::File,
    })
    .xsmall()
    .text_color(if row.is_dir { palette.accent } else { palette.secondary })
}

fn render_row_name(row: &Row, badge: Option<char>, palette: Palette) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_sm()
        .when_some(badge.filter(|badge| *badge != '•'), |name, badge| {
            name.text_color(get_badge_color(badge, palette))
        })
        .child(row.name.clone())
}

fn render_badge(badge: char, palette: Palette) -> impl IntoElement {
    div()
        .text_xs()
        .text_color(get_badge_color(badge, palette))
        .child(if badge == '?' { "U".to_string() } else { badge.to_string() })
}
