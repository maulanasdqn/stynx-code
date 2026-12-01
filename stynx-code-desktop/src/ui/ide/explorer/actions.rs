use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, Entity, Window};

use super::{Explorer, Row};
use crate::state::ide::{IdeState, extract_name, extract_parent};
use crate::ui::dialogs::{TextPrompt, confirm_destructive};

impl Explorer {
    pub(super) fn create_entry(ide: Entity<IdeState>, dir: String, is_dir: bool, window: &mut Window, cx: &mut App) {
        TextPrompt::new(if is_dir { "New Folder" } else { "New File" })
            .with_placeholder(if is_dir { "folder name" } else { "file name" })
            .with_ok_label("Create")
            .open(window, cx, move |name, window, cx| {
                let path = if dir.is_empty() { name } else { format!("{dir}/{name}") };
                ide.update(cx, |ide, cx| ide.create_entry(path, is_dir, window, cx));
            });
    }

    fn rename(ide: Entity<IdeState>, path: String, window: &mut Window, cx: &mut App) {
        let current = extract_name(&path).to_string();
        TextPrompt::new("Rename").with_initial(current.clone()).with_ok_label("Rename").open(window, cx, move |name, _, cx| {
            if name == current {
                return;
            }
            let parent = extract_parent(&path);
            let target = if parent.is_empty() { name } else { format!("{parent}/{name}") };
            ide.update(cx, |ide, cx| ide.rename_entry(path.clone(), target, cx));
        });
    }

    fn delete(ide: Entity<IdeState>, path: String, window: &mut Window, cx: &mut App) {
        confirm_destructive(
            window,
            cx,
            &format!("Delete \"{}\"?", extract_name(&path)),
            "This permanently removes it from disk.",
            "Delete",
            move |cx| ide.update(cx, |ide, cx| ide.delete_entry(path, cx)),
        );
    }

    pub(super) fn build_row_menu(menu: PopupMenu, ide: &Entity<IdeState>, row: &Row) -> PopupMenu {
        let dir = if row.is_dir { row.path.clone() } else { extract_parent(&row.path).to_string() };
        let (file_ide, folder_ide, rename_ide, delete_ide) = (ide.clone(), ide.clone(), ide.clone(), ide.clone());
        let (file_dir, folder_dir) = (dir.clone(), dir);
        let (rename_path, delete_path) = (row.path.clone(), row.path.clone());
        menu.item(PopupMenuItem::new("New File").on_click(move |_, window, cx| {
            Self::create_entry(file_ide.clone(), file_dir.clone(), false, window, cx)
        }))
        .item(PopupMenuItem::new("New Folder").on_click(move |_, window, cx| {
            Self::create_entry(folder_ide.clone(), folder_dir.clone(), true, window, cx)
        }))
        .separator()
        .item(PopupMenuItem::new("Rename…").on_click(move |_, window, cx| {
            Self::rename(rename_ide.clone(), rename_path.clone(), window, cx)
        }))
        .item(PopupMenuItem::new("Delete").danger().on_click(move |_, window, cx| {
            Self::delete(delete_ide.clone(), delete_path.clone(), window, cx)
        }))
    }
}
