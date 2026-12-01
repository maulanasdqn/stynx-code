use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Window,
    div, prelude::FluentBuilder as _, px,
};

use super::{GitPanel, Section};
use crate::domain::ide_git::GitStatus;
use crate::ui::theme::{self, Palette};

impl Render for GitPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let ide = self.ide.read(cx);
        let status = ide.git().clone();
        let busy = ide.git_busy();
        let has_message = !self.message.read(cx).value().trim().is_empty();
        let commit = CommitState {
            is_busy: busy,
            can_commit: !busy && !status.staged.is_empty() && has_message,
            staged_count: status.staged.len(),
        };

        let header = self.render_header(palette);

        if !status.is_repo {
            return v_flex().size_full().child(header).child(render_repo_notice(palette));
        }

        v_flex()
            .size_full()
            .child(header)
            .child(render_branch_row(&status, palette))
            .child(self.render_commit_box(commit, cx))
            .child(self.render_changes(&status, palette))
    }
}

struct CommitState {
    is_busy: bool,
    can_commit: bool,
    staged_count: usize,
}

impl GitPanel {
    fn render_header(&self, palette: Palette) -> impl IntoElement {
        let ide = self.ide.clone();
        h_flex()
            .px_3()
            .pr_1()
            .h(px(36.))
            .border_b_1()
            .border_color(palette.separator)
            .child(div().flex_1().text_sm().font_weight(FontWeight::SEMIBOLD).child("Source Control"))
            .child(
                Button::new("git-refresh")
                    .ghost()
                    .xsmall()
                    .icon(IconName::RefreshCw)
                    .tooltip("Refresh")
                    .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.refresh_git(cx))),
            )
    }

    fn render_commit_box(&self, commit: CommitState, cx: &Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .p_2()
            .child(Textarea::new(&self.message))
            .child(
                Button::new("git-commit")
                    .primary()
                    .small()
                    .w_full()
                    .loading(commit.is_busy)
                    .disabled(!commit.can_commit)
                    .label(format_commit_label(commit.staged_count))
                    .on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))),
            )
    }

    fn render_changes(&self, status: &GitStatus, palette: Palette) -> impl IntoElement {
        let sections = [
            (Section::Conflicted, &status.conflicted),
            (Section::Staged, &status.staged),
            (Section::Unstaged, &status.unstaged),
        ];
        let empty = sections.iter().all(|(_, entries)| entries.is_empty());
        v_flex()
            .id("git-changes")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .pb_2()
            .when(empty, |list| {
                list.child(div().px_3().py_2().text_sm().text_color(palette.secondary).child("No changes."))
            })
            .children(
                sections
                    .into_iter()
                    .filter(|(_, entries)| !entries.is_empty())
                    .map(|(section, entries)| self.render_section(section, entries, &status.prefix, palette)),
            )
    }
}

fn render_repo_notice(palette: Palette) -> impl IntoElement {
    div()
        .p_3()
        .text_sm()
        .text_color(palette.secondary)
        .child("This workspace isn't a Git repository.")
}

fn render_branch_row(status: &GitStatus, palette: Palette) -> impl IntoElement {
    let branch = if status.detached {
        "detached HEAD".to_string()
    } else {
        status.branch.clone().unwrap_or_else(|| "no branch".into())
    };
    h_flex()
        .gap_1p5()
        .px_3()
        .pt_2()
        .text_sm()
        .child(Icon::new(IconName::GitBranch).xsmall().text_color(palette.secondary))
        .child(div().flex_1().min_w_0().truncate().child(branch))
        .when_some(status.ahead.filter(|n| *n > 0), |row, ahead| {
            row.child(div().text_xs().text_color(palette.secondary).child(format!("↑{ahead}")))
        })
        .when_some(status.behind.filter(|n| *n > 0), |row, behind| {
            row.child(div().text_xs().text_color(palette.secondary).child(format!("↓{behind}")))
        })
}

fn format_commit_label(staged_count: usize) -> String {
    if staged_count > 0 {
        format!("Commit {staged_count} file{}", if staged_count == 1 { "" } else { "s" })
    } else {
        "Commit".to_string()
    }
}
