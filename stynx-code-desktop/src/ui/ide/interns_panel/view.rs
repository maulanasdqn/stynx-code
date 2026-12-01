use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::InternsPanel;
use super::rows::build_rows;
use crate::application::interns::InternEntry;
use crate::ui::theme;

impl Render for InternsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let rows = build_rows(self.app.read(cx).interns(), &self.configs);
        let cards: Vec<AnyElement> = rows.iter().map(|row| self.render_row(row, palette, cx)).collect();
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .gap_0p5()
                    .pl_3()
                    .pr_2()
                    .pt_2()
                    .pb_1()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.secondary)
                            .child("Interns"),
                    )
                    .child(
                        Button::new("interns-add")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .tooltip("Add Intern")
                            .on_click(cx.listener(|panel, _, window, cx| {
                                let draft = InternEntry { provider: "deepseek".into(), ..Default::default() };
                                panel.open_form(draft, None, window, cx)
                            })),
                    )
                    .child(
                        Button::new("interns-refresh")
                            .ghost()
                            .xsmall()
                            .icon(IconName::RefreshCw)
                            .tooltip("Refresh")
                            .on_click(cx.listener(|panel, _, _, cx| panel.refresh(cx))),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(palette.tertiary)
                    .child("Interns are cheaper models the agent can delegate tasks to. They're saved in ~/.stynx/settings.json."),
            )
            .when(self.pending_reload, |panel| {
                panel.child(
                    v_flex()
                        .mx_3()
                        .mb_2()
                        .gap_1p5()
                        .px_2p5()
                        .py_2()
                        .rounded(px(10.))
                        .bg(palette.accent_soft)
                        .text_xs()
                        .child("Reload the agent to apply these changes.")
                        .child(
                            Button::new("interns-reload")
                                .xsmall()
                                .primary()
                                .label("Reload Agent")
                                .on_click(cx.listener(|panel, _, _, cx| panel.restart_agent(cx))),
                        ),
                )
            })
            .when_some(self.error.clone(), |panel, error| {
                panel.child(div().px_3().pb_2().text_xs().text_color(palette.red).child(error))
            })
            .child(
                v_flex()
                    .id("interns-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .px_1p5()
                    .pb_3()
                    .gap_0p5()
                    .children(cards)
                    .when(rows.is_empty(), |list| {
                        list.child(
                            div()
                                .px_2()
                                .py_2()
                                .text_sm()
                                .text_color(palette.tertiary)
                                .child("No interns yet. Add one to let the agent delegate work."),
                        )
                    }),
            )
    }
}
