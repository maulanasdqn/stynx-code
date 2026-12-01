use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::InternsPanel;
use super::rows::InternRow;
use crate::ui::dialogs::{TextPrompt, confirm_destructive};
use crate::ui::theme::Palette;

impl InternsPanel {
    pub(super) fn render_row(&self, row: &InternRow, palette: Palette, cx: &mut Context<Self>) -> AnyElement {
        let name = row.name.clone();
        let key_button = self.render_key_button(row);
        let edit = Self::render_edit_button(row, cx);
        let delete = Self::render_delete_button(row, cx);

        v_flex()
            .id(SharedString::from(format!("intern-{name}")))
            .gap_0p5()
            .px_2()
            .py_1p5()
            .rounded(px(10.))
            .hover(move |style| style.bg(palette.hover))
            .child(
                h_flex()
                    .gap_2()
                    .child(render_status_dot(row.available, palette))
                    .child(render_name(row, cx))
                    .child(div().flex_1().min_w_0().truncate().text_xs().text_color(palette.secondary).child(row.state()))
                    .children(key_button)
                    .child(edit)
                    .children(delete),
            )
            .child(render_model_line(row, palette, cx))
            .when(!row.description.is_empty(), |card| {
                card.child(div().pl(px(15.)).text_xs().text_color(palette.tertiary).child(row.description.clone()))
            })
            .into_any_element()
    }

    fn render_key_button(&self, row: &InternRow) -> Option<Button> {
        let name = &row.name;
        (!row.available && !row.key_env.is_empty()).then(|| {
            let app = self.app.clone();
            let provider = row.provider.clone();
            let key_env = row.key_env.clone();
            Button::new(SharedString::from(format!("intern-key-{name}")))
                .ghost()
                .xsmall()
                .icon(IconName::Key)
                .tooltip(format!("Set {key_env}"))
                .on_click(move |_, window, cx| {
                    let app = app.clone();
                    let env = key_env.clone();
                    TextPrompt::new(format!("API key · {provider}"))
                        .with_hint(format!("Stored to ~/.stynx/keys.json and exported as {key_env}"))
                        .with_placeholder("Paste API key…")
                        .masked()
                        .open(window, cx, move |value, _, cx| {
                            let env = env.clone();
                            app.update(cx, |app, cx| app.save_intern_key(env, value, cx))
                        });
                })
        })
    }

    fn render_edit_button(row: &InternRow, cx: &Context<Self>) -> Button {
        let (draft, previous) = row.draft();
        Button::new(SharedString::from(format!("intern-edit-{}", row.name)))
            .ghost()
            .xsmall()
            .icon(IconName::Pencil)
            .tooltip("Edit")
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.open_form(draft.clone(), previous.clone(), window, cx)
            }))
    }

    fn render_delete_button(row: &InternRow, cx: &Context<Self>) -> Option<Button> {
        row.config.is_some().then(|| {
            let name = row.name.clone();
            Button::new(SharedString::from(format!("intern-delete-{name}")))
                .ghost()
                .xsmall()
                .icon(IconName::Trash)
                .tooltip("Remove")
                .on_click(cx.listener(move |_, _, window, cx| {
                    let panel = cx.entity();
                    let name = name.clone();
                    confirm_destructive(
                        window,
                        cx,
                        &format!("Remove intern \"{name}\"?"),
                        "It will be removed from ~/.stynx/settings.json. Its API key stays in keys.json.",
                        "Remove",
                        move |cx| panel.update(cx, |panel, cx| panel.delete(name, cx)),
                    );
                }))
        })
    }
}

fn render_status_dot(is_available: bool, palette: Palette) -> impl IntoElement {
    div()
        .size(px(7.))
        .flex_shrink_0()
        .rounded_full()
        .bg(if is_available { palette.green } else { palette.orange })
}

fn render_name(row: &InternRow, cx: &App) -> impl IntoElement {
    div()
        .min_w_0()
        .truncate()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .font_family(cx.theme().mono_font_family.clone())
        .child(row.name.clone())
}

fn render_model_line(row: &InternRow, palette: Palette, cx: &App) -> impl IntoElement {
    div()
        .pl(px(15.))
        .truncate()
        .text_xs()
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(palette.secondary)
        .child(format!("{} · {}", row.provider, row.model))
}
