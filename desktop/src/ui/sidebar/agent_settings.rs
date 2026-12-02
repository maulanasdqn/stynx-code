use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::domain::models::InternSummary;
use crate::ui::dialogs::TextPrompt;
use crate::ui::theme::Palette;
use crate::ui::providers::OpenRequest;

use super::{Choices, SidebarView, render_empty_note, render_field, render_section, render_stat_row};

struct RowStyle {
    palette: Palette,
    mono: SharedString,
}

impl SidebarView {
    pub(super) fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = self.app.read(cx);
        let mode_label: SharedString = app.mode().label().into();
        let Some(info) = app.session_settings().cloned() else { return };
        let key = (
            info.current_provider.clone(),
            info.model_id.clone(),
            info.workspace_path.clone(),
            info.main_providers.clone(),
        );
        self.mode.update(cx, |select, cx| select.set_selected_value(&mode_label, window, cx));
        if self.synced_info.as_ref() == Some(&key) {
            return;
        }
        self.synced_info = Some(key);

        let providers: Choices = info.main_providers.iter().map(|p| p.clone().into()).collect();
        let current: SharedString = info.current_provider.clone().into();
        self.provider.update(cx, |select, cx| {
            select.set_items(providers, window, cx);
            select.set_selected_value(&current, window, cx);
        });

        let presets = build_model_presets(&info.model_presets, &info.model_id);
        let model_id: SharedString = info.model_id.clone().into();
        self.model.update(cx, |select, cx| {
            select.set_items(presets, window, cx);
            select.set_selected_value(&model_id, window, cx);
        });
        self.model_input.update(cx, |input, cx| input.set_value(info.model_id.clone(), window, cx));
    }

    pub(super) fn render_model_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let streaming = self.chat.read(cx).is_streaming();
        let (input_tokens, output_tokens) = self.chat.read(cx).tokens();
        let has_presets = app.session_settings().is_some_and(|settings| !settings.model_presets.is_empty());
        let app_handle = self.app.clone();
        render_section("Model", palette)
            .when(app.session_settings().is_some(), |section| {
                section
                    .child(render_field(
                        "Main agent",
                        Select::new(&self.provider).small().disabled(streaming).into_any_element(),
                        palette,
                    ))
                    .child(render_field(
                        "Model",
                        if has_presets {
                            Select::new(&self.model).small().into_any_element()
                        } else {
                            Input::new(&self.model_input).small().into_any_element()
                        },
                        palette,
                    ))
            })
            .child(render_stat_row("Status", app.status().to_string(), palette))
            .child(render_stat_row("Tokens", format!("in {input_tokens} · out {output_tokens}"), palette))
            .child(
                div().px_2().pt_1().child(
                    Button::new("manage-providers")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plug)
                        .label("Manage providers")
                        .on_click(move |_, window, cx| {
                            let request = OpenRequest { app: app_handle.clone(), selected: None };
                            crate::ui::providers::open(request, window, cx)
                        }),
                ),
            )
    }

    pub(super) fn render_permission_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let thinking = self.app.read(cx).thinking();
        let app = self.app.clone();
        render_section("Permission", palette)
            .child(render_field("Mode", Select::new(&self.mode).small().into_any_element(), palette))
            .child(
                div().px_2().py_1().child(
                    Switch::new("thinking")
                        .small()
                        .label("Thinking")
                        .checked(thinking)
                        .on_change(move |checked, _, cx| {
                            let checked = *checked;
                            app.update(cx, |app, cx| app.set_thinking(checked, cx))
                        }),
                ),
            )
    }

    pub(super) fn render_interns_section(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let interns = self.app.read(cx).interns().to_vec();
        let style = RowStyle { palette, mono: cx.theme().mono_font_family.clone() };
        let rows = interns.iter().map(|intern| self.render_intern_row(intern, &style));
        render_section("Interns", palette)
            .children(rows)
            .when(interns.is_empty(), |section| section.child(render_empty_note("No interns configured", palette)))
    }

    fn render_intern_row(&self, intern: &InternSummary, style: &RowStyle) -> AnyElement {
        let palette = style.palette;
        let key_button = self.render_key_button(intern);
        h_flex()
            .items_start()
            .gap_2()
            .px_2()
            .py_1()
            .child(
                Icon::new(if intern.available { IconName::UserCheck } else { IconName::UserX })
                    .small()
                    .mt(px(2.))
                    .text_color(if intern.available { palette.green } else { palette.secondary }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(render_intern_head(intern, key_button, style))
                    .when(!intern.description.is_empty(), |column| {
                        column.child(div().text_xs().text_color(palette.secondary).child(intern.description.clone()))
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(palette.tertiary)
                            .child(format!("{} · {}", intern.provider, intern.model)),
                    ),
            )
            .into_any_element()
    }

    fn render_key_button(&self, intern: &InternSummary) -> Option<Button> {
        (!intern.available).then(|| {
            let app = self.app.clone();
            let provider = intern.provider.clone();
            let key_env = intern.key_env.clone();
            Button::new(SharedString::from(format!("intern-key-{}", intern.name)))
                .ghost()
                .xsmall()
                .icon(IconName::Key)
                .tooltip(format!("Set {}", intern.key_env))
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
}

fn render_intern_head(intern: &InternSummary, key_button: Option<Button>, style: &RowStyle) -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(div().font_family(style.mono.clone()).text_sm().child(intern.name.clone()))
        .when(intern.available, |head| {
            head.child(div().text_xs().text_color(style.palette.green).child("ready"))
        })
        .children(key_button)
}

fn build_model_presets(base: &[String], current: &str) -> Choices {
    let mut presets: Choices = base.iter().map(|id| id.clone().into()).collect();
    if !current.is_empty() && !base.iter().any(|id| id == current) {
        presets.insert(0, current.to_string().into());
    }
    presets
}
