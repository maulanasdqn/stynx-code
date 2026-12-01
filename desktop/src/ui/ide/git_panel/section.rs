use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{FontWeight, IntoElement, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _};

use super::{GitPanel, Section};
use crate::domain::ide_git::GitEntry;
use crate::ui::theme::Palette;

impl GitPanel {
    pub(super) fn render_section(
        &self,
        section: Section,
        entries: &[GitEntry],
        prefix: &str,
        palette: Palette,
    ) -> impl IntoElement {
        let paths: Vec<String> = entries.iter().map(|entry| entry.path.clone()).collect();
        let title = match section {
            Section::Conflicted => "Merge Conflicts",
            Section::Staged => "Staged Changes",
            Section::Unstaged => "Changes",
        };
        let header = h_flex()
            .gap_2()
            .px_3()
            .pt_2()
            .pb_1()
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(palette.secondary).child(title))
            .child(render_count(entries.len(), palette))
            .child(div().flex_1())
            .map(|header| match section {
                Section::Staged => header.child(self.render_unstage_all(paths.clone())),
                Section::Unstaged => header
                    .child(self.render_discard_all(paths.clone()))
                    .child(self.render_stage_all(paths.clone())),
                Section::Conflicted => header,
            });
        v_flex()
            .child(header)
            .children(entries.iter().map(|entry| self.render_row(entry, section, prefix, palette)))
    }

    fn render_unstage_all(&self, paths: Vec<String>) -> Button {
        let ide = self.ide.clone();
        Button::new("git-unstage-all")
            .ghost()
            .xsmall()
            .icon(IconName::Minus)
            .tooltip("Unstage All")
            .on_click(move |_, _, cx| Self::unstage(&ide, paths.clone(), cx))
    }

    fn render_discard_all(&self, paths: Vec<String>) -> Button {
        let ide = self.ide.clone();
        Button::new("git-discard-all")
            .ghost()
            .xsmall()
            .icon(IconName::Undo2)
            .tooltip("Discard All")
            .on_click(move |_, window, cx| Self::discard(ide.clone(), paths.clone(), window, cx))
    }

    fn render_stage_all(&self, paths: Vec<String>) -> Button {
        let ide = self.ide.clone();
        Button::new("git-stage-all")
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .tooltip("Stage All")
            .on_click(move |_, _, cx| Self::stage(&ide, paths.clone(), cx))
    }
}

fn render_count(count: usize, palette: Palette) -> impl IntoElement {
    div()
        .px_1p5()
        .rounded_full()
        .bg(palette.hover)
        .text_xs()
        .text_color(palette.secondary)
        .child(count.to_string())
}
