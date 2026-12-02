use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};
use stynx_agent::{KeySource, ProviderStatus};
use stynx_providers::catalog::KeyPolicy;

use super::ProviderDialog;
use super::detail::render_note;
use crate::ui::theme::{self, Palette};

const MAX_MODEL_CHIPS: usize = 18;

fn render_section(title: &str, body: impl IntoElement, palette: Palette) -> AnyElement {
    v_flex()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.secondary)
                .child(title.to_uppercase()),
        )
        .child(body)
        .into_any_element()
}

impl ProviderDialog {
    pub(super) fn render_key_section(&self, status: &ProviderStatus, cx: &mut Context<Self>) -> Option<AnyElement> {
        if status.spec.key_policy == KeyPolicy::Unused {
            return None;
        }
        let palette = *theme::get_palette(cx);
        let key_url = status.spec.key_url;
        let is_set = matches!(status.key_source, KeySource::Saved | KeySource::Environment | KeySource::ClaudeLogin);
        let note_color = if is_set { palette.green } else { palette.secondary };
        let note_icon = if is_set { IconName::ShieldCheck } else { IconName::Info };
        let body = v_flex()
            .gap_1p5()
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.api_key).small().mask_toggle()))
                    .when(!key_url.is_empty(), |row| {
                        row.child(
                            Button::new("provider-get-key")
                                .ghost()
                                .small()
                                .icon(IconName::ExternalLink)
                                .label("Get a key")
                                .on_click(move |_, _, cx| cx.open_url(key_url)),
                        )
                    }),
            )
            .child(render_note(note_icon, &format_key_source(status), note_color));
        Some(render_section("API key", body, palette))
    }

    pub(super) fn render_enabled_section(&self, status: &ProviderStatus, cx: &mut Context<Self>) -> Option<AnyElement> {
        if status.spec.key_policy == KeyPolicy::Required {
            return None;
        }
        let palette = *theme::get_palette(cx);
        let body = v_flex()
            .gap_1p5()
            .child(
                Switch::new("provider-enabled")
                    .small()
                    .label("Show as a main agent choice")
                    .checked(self.is_enabled)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| this.set_enabled(*checked, cx))),
            )
            .child(render_note(
                IconName::Info,
                "Turn this on when the server runs. Then click Test connection to check it.",
                palette.secondary,
            ));
        Some(render_section("Availability", body, palette))
    }

    pub(super) fn render_model_section(&self, status: &ProviderStatus, cx: &mut Context<Self>) -> AnyElement {
        let palette = *theme::get_palette(cx);
        let fetched = self.fetched.get(status.spec.id);
        let models: Vec<String> = match fetched {
            Some(models) => models.clone(),
            None => status.spec.models.iter().map(|model| model.to_string()).collect(),
        };
        let typed = self.model.read(cx).value().trim().to_string();
        let shown = filter_models(&models, &typed);
        let hidden = shown.total.saturating_sub(shown.models.len());
        let note = match (fetched.is_some(), hidden) {
            (true, 0) => format!("{} models from the provider.", models.len()),
            (true, _) => format!("{} models from the provider. Type to filter {hidden} more.", models.len()),
            (false, _) => "Suggested models. Click Test connection to load the full list.".to_string(),
        };
        let chips: Vec<AnyElement> = shown.models.into_iter().map(|model| self.render_chip(model, cx)).collect();
        let body = v_flex()
            .gap_2()
            .child(Input::new(&self.model).small())
            .when(!chips.is_empty(), |body| body.child(h_flex().flex_wrap().gap_1p5().children(chips)))
            .child(render_note(IconName::Sparkles, &note, palette.secondary));
        render_section("Default model", body, palette)
    }

    fn render_chip(&self, model: String, cx: &mut Context<Self>) -> AnyElement {
        let palette = *theme::get_palette(cx);
        let is_current = model == self.model.read(cx).value().trim();
        let value = model.clone();
        div()
            .id(SharedString::from(format!("model-chip-{model}")))
            .px_2()
            .py_0p5()
            .rounded(px(6.))
            .border_1()
            .text_xs()
            .font_family(cx.theme().mono_font_family.clone())
            .cursor_pointer()
            .when(is_current, |chip| chip.bg(palette.accent_soft).border_color(palette.accent).text_color(palette.accent))
            .when(!is_current, |chip| {
                chip.border_color(palette.separator).text_color(palette.label).hover(move |style| style.bg(palette.hover))
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                let value = value.clone();
                this.model.update(cx, |input, cx| input.set_value(value, window, cx));
                cx.notify();
            }))
            .child(model)
            .into_any_element()
    }
}

pub(super) fn render_endpoint_section(
    base_url: &Entity<InputState>,
    status: &ProviderStatus,
    palette: Palette,
) -> Option<AnyElement> {
    if status.spec.is_native() {
        return None;
    }
    let note = if status.spec.needs_base_url() {
        format!("Required. For example: {}", status.spec.base_url_hint)
    } else {
        format!("Default: {}", status.spec.base_url)
    };
    let body = v_flex()
        .gap_1p5()
        .child(Input::new(base_url).small())
        .child(render_note(IconName::Link, &note, palette.secondary));
    Some(render_section("Base URL", body, palette))
}

struct ShownModels {
    models: Vec<String>,
    total: usize,
}

fn filter_models(models: &[String], typed: &str) -> ShownModels {
    let query = typed.to_lowercase();
    let is_exact = models.iter().any(|model| *model == typed);
    let matching: Vec<&String> = models
        .iter()
        .filter(|model| query.is_empty() || is_exact || model.to_lowercase().contains(&query))
        .collect();
    let total = matching.len();
    let models = matching.into_iter().take(MAX_MODEL_CHIPS).cloned().collect();
    ShownModels { models, total }
}

fn format_key_source(status: &ProviderStatus) -> String {
    let key_env = &status.endpoint.key_env;
    match status.key_source {
        KeySource::Saved => format!("Saved in ~/.stynx/keys.json as {key_env}."),
        KeySource::Environment => format!("Read from {key_env} in your environment."),
        KeySource::ClaudeLogin => "Signed in with your Claude login. An API key is optional.".to_string(),
        KeySource::OpenRouterKey => "Uses OPENROUTER_API_KEY through OpenRouter. Paste an Anthropic key to use the API directly.".to_string(),
        KeySource::Missing if status.spec.key_policy == KeyPolicy::Optional => {
            format!("Optional. Save sets {key_env} in ~/.stynx/keys.json.")
        }
        KeySource::Missing | KeySource::Unused => format!("Save sets {key_env} in ~/.stynx/keys.json."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_shows_all_for_an_exact_match() {
        let models: Vec<String> = ["gpt-5", "gpt-5-mini", "gpt-4.1"].map(String::from).to_vec();
        assert_eq!(filter_models(&models, "gpt-5").models.len(), 3);
        assert_eq!(filter_models(&models, "mini").models, ["gpt-5-mini"]);
        let many: Vec<String> = (0..40).map(|number| format!("model-{number}")).collect();
        let shown = filter_models(&many, "");
        assert_eq!((shown.models.len(), shown.total), (MAX_MODEL_CHIPS, 40));
    }
}
