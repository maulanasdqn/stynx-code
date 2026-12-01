use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::domain::ide_git::GitStatus;
use crate::state::ide::{IdeState, TabContent, name_of, parent_of};
use crate::ui::TooltipText as _;
use crate::ui::dialogs::{TextPrompt, confirm_destructive};
use crate::ui::theme::{self, Palette};

const ROW_HEIGHT: f32 = 24.;
const INDENT: f32 = 14.;

#[derive(Clone)]
struct Row {
    path: String,
    name: String,
    is_dir: bool,
    depth: usize,
    open: bool,
}

/// The file tree of the workspace, with git badges and file actions.
pub struct Explorer {
    ide: Entity<IdeState>,
    scroll: UniformListScrollHandle,
    _subscription: Subscription,
}

impl Explorer {
    pub fn new(ide: Entity<IdeState>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&ide, |_, _, cx| cx.notify());
        Self { ide, scroll: UniformListScrollHandle::new(), _subscription: subscription }
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        fn walk(ide: &IdeState, dir: &str, depth: usize, rows: &mut Vec<Row>) {
            let Some(children) = ide.children(dir) else { return };
            for node in children {
                let open = node.is_dir && ide.is_expanded(&node.path);
                rows.push(Row { path: node.path.clone(), name: node.name.clone(), is_dir: node.is_dir, depth, open });
                if open {
                    walk(ide, &node.path, depth + 1, rows);
                }
            }
        }
        let mut rows = Vec::new();
        walk(self.ide.read(cx), "", 0, &mut rows);
        rows
    }

    fn new_entry(ide: Entity<IdeState>, dir: String, is_dir: bool, window: &mut Window, cx: &mut App) {
        TextPrompt::new(if is_dir { "New Folder" } else { "New File" })
            .placeholder(if is_dir { "folder name" } else { "file name" })
            .ok_label("Create")
            .open(window, cx, move |name, window, cx| {
                let path = if dir.is_empty() { name } else { format!("{dir}/{name}") };
                ide.update(cx, |ide, cx| ide.create_entry(path, is_dir, window, cx));
            });
    }

    fn rename(ide: Entity<IdeState>, path: String, window: &mut Window, cx: &mut App) {
        let current = name_of(&path).to_string();
        TextPrompt::new("Rename").initial(current.clone()).ok_label("Rename").open(window, cx, move |name, _, cx| {
            if name == current {
                return;
            }
            let parent = parent_of(&path);
            let target = if parent.is_empty() { name } else { format!("{parent}/{name}") };
            ide.update(cx, |ide, cx| ide.rename_entry(path.clone(), target, cx));
        });
    }

    fn delete(ide: Entity<IdeState>, path: String, window: &mut Window, cx: &mut App) {
        confirm_destructive(
            window,
            cx,
            &format!("Delete \"{}\"?", name_of(&path)),
            "This permanently removes it from disk.",
            "Delete",
            move |cx| ide.update(cx, |ide, cx| ide.delete_entry(path, cx)),
        );
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.ide.update(cx, |ide, cx| {
            let dirs: Vec<String> = std::iter::once(String::new())
                .chain(ide_loaded_dirs(ide))
                .collect();
            for dir in dirs {
                ide.load_dir(dir, cx);
            }
            ide.refresh_git(cx);
        });
    }
}

fn ide_loaded_dirs(ide: &IdeState) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut queue = vec![String::new()];
    while let Some(dir) = queue.pop() {
        if let Some(children) = ide.children(&dir) {
            for node in children.iter().filter(|node| node.is_dir && ide.children(&node.path).is_some()) {
                dirs.push(node.path.clone());
                queue.push(node.path.clone());
            }
        }
    }
    dirs
}

/// Git status letters keyed by workspace-relative path; folders containing
/// changes get a dot.
fn git_badges(status: &GitStatus) -> HashMap<String, char> {
    fn priority(badge: char) -> u8 {
        match badge {
            'U' => 4,
            'D' => 3,
            'M' | 'A' | 'R' => 2,
            '?' => 1,
            _ => 0,
        }
    }
    let prefix = if status.prefix.is_empty() { String::new() } else { format!("{}/", status.prefix) };
    let mut badges: HashMap<String, char> = HashMap::new();
    for entry in status.conflicted.iter().chain(&status.staged).chain(&status.unstaged) {
        let Some(path) = entry.path.strip_prefix(prefix.as_str()) else { continue };
        let badge = entry.status.chars().next().unwrap_or('M');
        let current = badges.get(path).copied();
        if current.is_none_or(|current| priority(badge) > priority(current)) {
            badges.insert(path.to_string(), badge);
        }
        let mut dir = parent_of(path);
        while !dir.is_empty() {
            badges.entry(dir.to_string()).or_insert('•');
            dir = parent_of(dir);
        }
    }
    badges
}

fn badge_color(badge: char, palette: Palette) -> gpui_kit::Hsla {
    match badge {
        '?' | 'A' => palette.green,
        'D' | 'U' => palette.red,
        '•' => palette.secondary,
        _ => palette.orange,
    }
}

impl Render for Explorer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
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
        let badges = Rc::new(git_badges(ide_state.git()));
        let rows = Rc::new(self.rows(cx));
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
                    .on_click(move |_, window, cx| Self::new_entry(ide.clone(), String::new(), false, window, cx))
            })
            .child({
                let ide = self.ide.clone();
                Button::new("explorer-new-folder")
                    .ghost()
                    .xsmall()
                    .icon(IconName::FolderPlus)
                    .tooltip("New Folder")
                    .on_click(move |_, window, cx| Self::new_entry(ide.clone(), String::new(), true, window, cx))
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
                        let menu_path = row.path.clone();
                        let menu_is_dir = row.is_dir;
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
                            .tooltip_text(row.path.clone())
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
                                        name.text_color(badge_color(badge, palette))
                                    })
                                    .child(row.name.clone()),
                            )
                            .when_some(badge, |item, badge| {
                                item.child(
                                    div()
                                        .text_xs()
                                        .text_color(badge_color(badge, palette))
                                        .child(if badge == '?' { "U".to_string() } else { badge.to_string() }),
                                )
                            })
                            .context_menu(move |menu, _, _| {
                                let dir = if menu_is_dir { menu_path.clone() } else { parent_of(&menu_path).to_string() };
                                let (file_ide, folder_ide, rename_ide, delete_ide) =
                                    (menu_ide.clone(), menu_ide.clone(), menu_ide.clone(), menu_ide.clone());
                                let (file_dir, folder_dir) = (dir.clone(), dir);
                                let (rename_path, delete_path) = (menu_path.clone(), menu_path.clone());
                                menu.item(PopupMenuItem::new("New File").on_click(move |_, window, cx| {
                                    Self::new_entry(file_ide.clone(), file_dir.clone(), false, window, cx)
                                }))
                                .item(PopupMenuItem::new("New Folder").on_click(move |_, window, cx| {
                                    Self::new_entry(folder_ide.clone(), folder_dir.clone(), true, window, cx)
                                }))
                                .separator()
                                .item(PopupMenuItem::new("Rename…").on_click(move |_, window, cx| {
                                    Self::rename(rename_ide.clone(), rename_path.clone(), window, cx)
                                }))
                                .item(PopupMenuItem::new("Delete").danger().on_click(move |_, window, cx| {
                                    Self::delete(delete_ide.clone(), delete_path.clone(), window, cx)
                                }))
                            })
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
                        .tooltip_text(message.clone())
                        .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.set_message("", cx)))
                        .child(message),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ide_git::GitEntry;

    #[test]
    fn badges_mark_files_and_parent_folders() {
        let status = GitStatus {
            is_repo: true,
            prefix: "app".into(),
            unstaged: vec![
                GitEntry { path: "app/src/main.rs".into(), orig_path: None, status: "M".into() },
                GitEntry { path: "other/x.rs".into(), orig_path: None, status: "M".into() },
            ],
            conflicted: vec![GitEntry { path: "app/src/main.rs".into(), orig_path: None, status: "U".into() }],
            ..GitStatus::default()
        };
        let badges = git_badges(&status);
        assert_eq!(badges.get("src/main.rs"), Some(&'U'));
        assert_eq!(badges.get("src"), Some(&'•'));
        assert!(!badges.contains_key("other/x.rs"));
    }
}
