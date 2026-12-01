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
use crate::ui::theme;

impl Render for GitPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let ide = self.ide.read(cx);
        let status = ide.git().clone();
        let busy = ide.git_busy();
        let has_message = !self.message.read(cx).value().trim().is_empty();
        let can_commit = !busy && !status.staged.is_empty() && has_message;
        let staged_count = status.staged.len();

        let header = h_flex()
            .px_3()
            .pr_1()
            .h(px(36.))
            .border_b_1()
            .border_color(palette.separator)
            .child(div().flex_1().text_sm().font_weight(FontWeight::SEMIBOLD).child("Source Control"))
            .child({
                let ide = self.ide.clone();
                Button::new("git-refresh")
                    .ghost()
                    .xsmall()
                    .icon(IconName::RefreshCw)
                    .tooltip("Refresh")
                    .on_click(move |_, _, cx| ide.update(cx, |ide, cx| ide.refresh_git(cx)))
            });

        if !status.is_repo {
            return v_flex().size_full().child(header).child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(palette.secondary)
                    .child("This workspace isn't a Git repository."),
            );
        }

        let branch = if status.detached {
            "detached HEAD".to_string()
        } else {
            status.branch.clone().unwrap_or_else(|| "no branch".into())
        };
        let sections = [
            (Section::Conflicted, &status.conflicted),
            (Section::Staged, &status.staged),
            (Section::Unstaged, &status.unstaged),
        ];
        let empty = sections.iter().all(|(_, entries)| entries.is_empty());

        v_flex()
            .size_full()
            .child(header)
            .child(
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
                    }),
            )
            .child(
                v_flex()
                    .gap_2()
                    .p_2()
                    .child(Textarea::new(&self.message))
                    .child(
                        Button::new("git-commit")
                            .primary()
                            .small()
                            .w_full()
                            .loading(busy)
                            .disabled(!can_commit)
                            .label(if staged_count > 0 {
                                format!("Commit {staged_count} file{}", if staged_count == 1 { "" } else { "s" })
                            } else {
                                "Commit".to_string()
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))),
                    ),
            )
            .child(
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
                    ),
            )
    }
}
