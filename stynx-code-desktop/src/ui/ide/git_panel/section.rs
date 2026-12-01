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
        let ide = self.ide.clone();
        let header = h_flex()
            .gap_2()
            .px_3()
            .pt_2()
            .pb_1()
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(palette.secondary).child(title))
            .child(
                div()
                    .px_1p5()
                    .rounded_full()
                    .bg(palette.hover)
                    .text_xs()
                    .text_color(palette.secondary)
                    .child(entries.len().to_string()),
            )
            .child(div().flex_1())
            .map(|header| match section {
                Section::Staged => {
                    let ide = ide.clone();
                    let paths = paths.clone();
                    header.child(
                        Button::new("git-unstage-all")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Minus)
                            .tooltip("Unstage All")
                            .on_click(move |_, _, cx| Self::unstage(&ide, paths.clone(), cx)),
                    )
                }
                Section::Unstaged => {
                    let (discard_ide, stage_ide) = (ide.clone(), ide.clone());
                    let (discard_paths, stage_paths) = (paths.clone(), paths.clone());
                    header
                        .child(
                            Button::new("git-discard-all")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Undo2)
                                .tooltip("Discard All")
                                .on_click(move |_, window, cx| {
                                    Self::discard(discard_ide.clone(), discard_paths.clone(), window, cx)
                                }),
                        )
                        .child(
                            Button::new("git-stage-all")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Plus)
                                .tooltip("Stage All")
                                .on_click(move |_, _, cx| Self::stage(&stage_ide, stage_paths.clone(), cx)),
                        )
                }
                Section::Conflicted => header,
            });
        v_flex()
            .child(header)
            .children(entries.iter().map(|entry| self.render_row(entry, section, prefix, palette)))
    }
}
