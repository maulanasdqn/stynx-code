use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::{GitPanel, Section};
use crate::domain::ide_git::GitEntry;
use crate::state::ide::{IdeState, extract_name, extract_parent};
use crate::ui::TooltipText as _;
use crate::ui::theme::Palette;

struct RowTarget {
    ide: Entity<IdeState>,
    path: String,
    workspace_path: Option<String>,
    section: Section,
    is_deleted: bool,
}

impl GitPanel {
    pub(super) fn render_row(&self, entry: &GitEntry, section: Section, prefix: &str, palette: Palette) -> AnyElement {
        let status = entry.status.chars().next().unwrap_or('M');
        let color = get_status_color(status, palette);
        let path = entry.path.clone();
        let deleted = status == 'D';
        let title = match &entry.orig_path {
            Some(orig) => format!("{orig} → {path}"),
            None => path.clone(),
        };
        let target = RowTarget {
            ide: self.ide.clone(),
            path: path.clone(),
            workspace_path: Self::strip_workspace_prefix(prefix, &path),
            section,
            is_deleted: deleted,
        };
        let actions = target.render_actions();

        h_flex()
            .id(SharedString::from(format!("git-{section:?}-{path}", section = section as u8)))
            .gap_1p5()
            .pl_3()
            .pr_2()
            .py_0p5()
            .cursor_pointer()
            .hover(move |style| style.bg(palette.hover))
            .with_tooltip(title)
            .on_click(move |_, window, cx| target.open_entry(window, cx))
            .child(render_name(&path, deleted))
            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.tertiary).child(extract_parent(&path).to_string()))
            .child(actions)
            .child(render_status_letter(status, color))
            .into_any_element()
    }
}

impl RowTarget {
    fn open_entry(&self, window: &mut Window, cx: &mut App) {
        let conflicted = self.section == Section::Conflicted;
        if conflicted || self.is_deleted {
            if let Some(open) = self.workspace_path.clone().filter(|_| !self.is_deleted) {
                self.ide.update(cx, |ide, cx| ide.open_file(open, window, cx));
            }
            return;
        }
        let path = self.path.clone();
        self.ide.update(cx, |ide, cx| ide.open_diff(path, self.section == Section::Staged, cx));
    }

    fn render_actions(&self) -> Div {
        let mut actions = h_flex().gap_0p5();
        if let Some(open) = self.workspace_path.clone().filter(|_| !self.is_deleted) {
            actions = actions.child(self.render_open_button(open));
        }
        if self.section == Section::Unstaged {
            actions = actions.child(self.render_discard_button());
        }
        actions.child(self.render_stage_button())
    }

    fn render_open_button(&self, open: String) -> Button {
        let ide = self.ide.clone();
        Button::new(SharedString::from(format!("git-open-{}", self.path)))
            .ghost()
            .xsmall()
            .icon(IconName::FileText)
            .tooltip("Open File")
            .on_click(move |_, window, cx| {
                let open = open.clone();
                ide.update(cx, |ide, cx| ide.open_file(open, window, cx))
            })
    }

    fn render_discard_button(&self) -> Button {
        let ide = self.ide.clone();
        let paths = vec![self.path.clone()];
        Button::new(SharedString::from(format!("git-discard-{}", self.path)))
            .ghost()
            .xsmall()
            .icon(IconName::Undo2)
            .tooltip("Discard Changes")
            .on_click(move |_, window, cx| GitPanel::discard(ide.clone(), paths.clone(), window, cx))
    }

    fn render_stage_button(&self) -> Button {
        let ide = self.ide.clone();
        let paths = vec![self.path.clone()];
        let path = &self.path;
        if self.section == Section::Staged {
            Button::new(SharedString::from(format!("git-unstage-{path}")))
                .ghost()
                .xsmall()
                .icon(IconName::Minus)
                .tooltip("Unstage")
                .on_click(move |_, _, cx| GitPanel::unstage(&ide, paths.clone(), cx))
        } else {
            Button::new(SharedString::from(format!("git-stage-{path}")))
                .ghost()
                .xsmall()
                .icon(IconName::Plus)
                .tooltip("Stage")
                .on_click(move |_, _, cx| GitPanel::stage(&ide, paths.clone(), cx))
        }
    }
}

fn get_status_color(status: char, palette: Palette) -> Hsla {
    match status {
        'M' => palette.orange,
        'A' | '?' => palette.green,
        'D' | 'U' => palette.red,
        'R' => palette.accent,
        _ => palette.secondary,
    }
}

fn render_name(path: &str, is_deleted: bool) -> impl IntoElement {
    div()
        .text_sm()
        .truncate()
        .when(is_deleted, |name| name.line_through())
        .child(extract_name(path).to_string())
}

fn render_status_letter(status: char, color: Hsla) -> impl IntoElement {
    div()
        .w(px(12.))
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(if status == '?' { "U".to_string() } else { status.to_string() })
}
