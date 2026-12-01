use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::{Disableable as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::InternForm;
use super::presets::{CUSTOM, is_valid, resolve_key_env};
use crate::application::interns::InternEntry;
use crate::state::app_state::AppState;
use crate::ui::theme::{self, Palette};

fn render_labeled(label: impl Into<SharedString>, control: impl IntoElement, palette: Palette) -> AnyElement {
    v_flex()
        .gap_1()
        .child(div().text_sm().text_color(palette.secondary).child(label.into()))
        .child(control)
        .into_any_element()
}

impl Render for InternForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::get_palette(cx);
        let entry = self.build_intern_entry(cx);
        let ready = !self.busy && is_valid(&entry);
        let key_label = match resolve_key_env(&entry) {
            Some(env) => format!("API key ({env})"),
            None => "API key".to_string(),
        };
        v_flex()
            .gap_3()
            .pb_1()
            .child(render_labeled("Name", Input::new(&self.name).small(), palette))
            .child(render_labeled("Provider", Select::new(&self.provider).small(), palette))
            .child(render_labeled("Model", Input::new(&self.model).small(), palette))
            .when(entry.provider == CUSTOM, |form| {
                form.child(render_labeled("Base URL", Input::new(&self.base_url).small(), palette))
            })
            .child(render_labeled("Key variable", Input::new(&self.key_env).small(), palette))
            .child(render_labeled(key_label, Input::new(&self.api_key).small().mask_toggle(), palette))
            .child(render_labeled("Description", Input::new(&self.description).small(), palette))
            .when_some(self.error.clone(), |form, error| {
                form.child(div().text_sm().text_color(palette.red).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("intern-cancel").label("Cancel").on_click(|_, window, cx| window.close_dialog(cx)))
                    .child(
                        Button::new("intern-save")
                            .primary()
                            .label(if self.busy { "Saving…" } else { "Save" })
                            .loading(self.busy)
                            .disabled(!ready)
                            .on_click(cx.listener(|form, _, window, cx| form.save(window, cx))),
                    ),
            )
    }
}

pub fn open(
    app: Entity<AppState>,
    draft: InternEntry,
    previous: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InternForm> {
    let title: SharedString = match &previous {
        Some(name) => format!("Edit {name}").into(),
        None => "Add Intern".into(),
    };
    let form = cx.new(|cx| InternForm::new(app, draft, previous, window, cx));
    let name = form.read(cx).name.clone();
    name.update(cx, |input, cx| input.focus(window, cx));
    let content = form.clone();
    window.open_dialog(cx, move |dialog, _, _| dialog.w(px(460.)).title(title.clone()).child(content.clone()));
    form
}
