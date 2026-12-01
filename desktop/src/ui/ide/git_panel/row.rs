use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::{GitPanel, Section};
use crate::domain::ide_git::GitEntry;
use crate::state::ide::{extract_name, extract_parent};
use crate::ui::TooltipText as _;
use crate::ui::theme::Palette;

impl GitPanel {
    pub(super) fn render_row(&self, entry: &GitEntry, section: Section, prefix: &str, palette: Palette) -> AnyElement {
        let status = entry.status.chars().next().unwrap_or('M');
        let color = match status {
            'M' => palette.orange,
            'A' | '?' => palette.green,
            'D' | 'U' => palette.red,
            'R' => palette.accent,
            _ => palette.secondary,
        };
        let path = entry.path.clone();
        let workspace_path = Self::strip_workspace_prefix(prefix, &path);
        let deleted = status == 'D';
        let title = match &entry.orig_path {
            Some(orig) => format!("{orig} → {path}"),
            None => path.clone(),
        };
        let ide = self.ide.clone();
        let show_path = path.clone();
        let show_workspace = workspace_path.clone();
        let mut actions = h_flex().gap_0p5();
        if let Some(open) = workspace_path.clone().filter(|_| !deleted) {
            let ide = ide.clone();
            actions = actions.child(
                Button::new(SharedString::from(format!("git-open-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::FileText)
                    .tooltip("Open File")
                    .on_click(move |_, window, cx| {
                        let open = open.clone();
                        ide.update(cx, |ide, cx| ide.open_file(open, window, cx))
                    }),
            );
        }
        if section == Section::Unstaged {
            let ide = ide.clone();
            let paths = vec![path.clone()];
            actions = actions.child(
                Button::new(SharedString::from(format!("git-discard-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Undo2)
                    .tooltip("Discard Changes")
                    .on_click(move |_, window, cx| Self::discard(ide.clone(), paths.clone(), window, cx)),
            );
        }
        {
            let ide = ide.clone();
            let paths = vec![path.clone()];
            actions = actions.child(if section == Section::Staged {
                Button::new(SharedString::from(format!("git-unstage-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Minus)
                    .tooltip("Unstage")
                    .on_click(move |_, _, cx| Self::unstage(&ide, paths.clone(), cx))
            } else {
                Button::new(SharedString::from(format!("git-stage-{path}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip("Stage")
                    .on_click(move |_, _, cx| Self::stage(&ide, paths.clone(), cx))
            });
        }

        h_flex()
            .id(SharedString::from(format!("git-{section:?}-{path}", section = section as u8)))
            .gap_1p5()
            .pl_3()
            .pr_2()
            .py_0p5()
            .cursor_pointer()
            .hover(move |style| style.bg(palette.hover))
            .with_tooltip(title)
            .on_click(move |_, window, cx| {
                let conflicted = section == Section::Conflicted;
                if conflicted || deleted {
                    if let Some(open) = show_workspace.clone().filter(|_| !deleted) {
                        ide.update(cx, |ide, cx| ide.open_file(open, window, cx));
                    }
                    return;
                }
                let path = show_path.clone();
                ide.update(cx, |ide, cx| ide.open_diff(path, section == Section::Staged, cx));
            })
            .child(
                div()
                    .text_sm()
                    .truncate()
                    .when(deleted, |name| name.line_through())
                    .child(extract_name(&path).to_string()),
            )
            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.tertiary).child(extract_parent(&path).to_string()))
            .child(actions)
            .child(
                div()
                    .w(px(12.))
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(if status == '?' { "U".to_string() } else { status.to_string() }),
            )
            .into_any_element()
    }
}
