use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::entry::{list_missing_inputs, format_preview};
use super::{Field, McpInstallForm, Scope};
use crate::ui::theme::{self, Palette};

fn render_field(field: &Field, palette: Palette) -> AnyElement {
    let input = &field.input;
    render_labeled(if input.required { format!("{} *", input.label) } else { input.label.clone() }, palette)
        .when(!input.description.is_empty(), |column| {
            column.child(div().text_xs().text_color(palette.tertiary).child(input.description.clone()))
        })
        .child(Input::new(&field.state).small().when(input.secret, |input| input.mask_toggle()))
        .into_any_element()
}

fn render_labeled(label: impl Into<SharedString>, palette: Palette) -> gpui_kit::Div {
    v_flex().gap_1().child(div().text_sm().text_color(palette.secondary).child(label.into()))
}

impl Render for McpInstallForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let values = self.build_values(cx);
        let missing = list_missing_inputs(&self.plan, &values).join(", ");
        let named = !self.name.read(cx).value().trim().is_empty();
        let ready = !self.busy && named && missing.is_empty();
        let scope = self.scope;
        v_flex()
            .gap_3()
            .pb_1()
            .when(!self.description.is_empty(), |form| {
                form.child(div().text_sm().text_color(palette.secondary).child(self.description.clone()))
            })
            .child(render_labeled("Name", palette).child(Input::new(&self.name).small()))
            .child(
                render_labeled("Scope", palette).child(
                    ButtonGroup::new("mcp-scope")
                        .small()
                        .outline()
                        .w_full()
                        .child(
                            Button::new("mcp-scope-workspace")
                                .flex_1()
                                .label("This workspace")
                                .selected(scope == Scope::Workspace),
                        )
                        .child(
                            Button::new("mcp-scope-user")
                                .flex_1()
                                .label("All workspaces")
                                .selected(scope == Scope::User),
                        )
                        .on_click(cx.listener(|form, selected: &Vec<usize>, _, cx| {
                            form.scope = if selected.contains(&1) { Scope::User } else { Scope::Workspace };
                            cx.notify();
                        })),
                ),
            )
            .children(self.fields.iter().map(|field| render_field(field, palette)))
            .child(
                div()
                    .px_2p5()
                    .py_2()
                    .rounded(px(8.))
                    .bg(palette.hover)
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_xs()
                    .text_color(palette.secondary)
                    .child(format_preview(&self.plan, &values)),
            )
            .child(div().text_xs().text_color(palette.tertiary).child(scope.destination()))
            .when(!missing.is_empty(), |form| {
                form.child(div().text_xs().text_color(palette.orange).child(format!("Required: {missing}")))
            })
            .when_some(self.error.clone(), |form, error| {
                form.child(div().text_sm().text_color(palette.red).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("mcp-install-cancel")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("mcp-install-confirm")
                            .primary()
                            .label(if self.busy { "Installing…" } else { "Install" })
                            .loading(self.busy)
                            .disabled(!ready)
                            .on_click(cx.listener(|form, _, window, cx| form.install(window, cx))),
                    ),
            )
    }
}
