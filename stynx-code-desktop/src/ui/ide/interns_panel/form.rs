use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{Disableable as _, IndexPath, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px,
};

use crate::application::interns::{InternEntry, save_at, settings_path};
use crate::runtime;
use crate::state::app_state::AppState;
use crate::ui::theme::{self, Palette};

type Choices = Vec<SharedString>;

struct Provider {
    id: &'static str,
    label: &'static str,
    key_env: &'static str,
}

const PROVIDERS: &[Provider] = &[
    Provider { id: "deepseek", label: "DeepSeek", key_env: "DEEPSEEK_API_KEY" },
    Provider { id: "openrouter", label: "OpenRouter", key_env: "OPENROUTER_API_KEY" },
    Provider { id: "openai", label: "OpenAI", key_env: "OPENAI_API_KEY" },
    Provider { id: "qwen", label: "Qwen", key_env: "QWEN_API_KEY" },
    Provider { id: "custom", label: "Custom (OpenAI-compatible)", key_env: "" },
];

const CUSTOM: &str = "custom";

fn preset_key_env(provider: &str) -> &'static str {
    PROVIDERS.iter().find(|preset| preset.id == provider).map_or("", |preset| preset.key_env)
}

fn filled(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// The variable the intern's API key is stored under: its own override, or
/// the provider's standard one.
fn key_env(entry: &InternEntry) -> Option<String> {
    filled(entry.api_key_env.as_deref())
        .or_else(|| filled(Some(preset_key_env(&entry.provider))))
        .map(str::to_string)
}

/// Name and model are required; a custom provider also needs its base URL
/// and the variable that holds its key.
fn is_valid(entry: &InternEntry) -> bool {
    !entry.name.trim().is_empty()
        && !entry.model.trim().is_empty()
        && (entry.provider != CUSTOM
            || (filled(entry.base_url.as_deref()).is_some() && filled(entry.api_key_env.as_deref()).is_some()))
}

pub fn settings_file() -> Result<PathBuf, String> {
    settings_path().ok_or_else(|| "cannot determine home directory".into())
}

/// Emitted once the intern was written to settings.json.
pub struct Saved;

/// The add/edit sheet for one intern. `previous` is the name the entry is
/// saved under, so a rename replaces it instead of adding a second one.
pub struct InternForm {
    app: Entity<AppState>,
    previous: Option<String>,
    providers: Vec<(String, SharedString)>,
    provider: Entity<SelectState<Choices>>,
    name: Entity<InputState>,
    model: Entity<InputState>,
    base_url: Entity<InputState>,
    key_env: Entity<InputState>,
    api_key: Entity<InputState>,
    description: Entity<InputState>,
    error: Option<String>,
    busy: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Saved> for InternForm {}

impl InternForm {
    fn new(
        app: Entity<AppState>,
        draft: InternEntry,
        previous: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut providers: Vec<(String, SharedString)> =
            PROVIDERS.iter().map(|preset| (preset.id.to_string(), preset.label.into())).collect();
        if !providers.iter().any(|(id, _)| *id == draft.provider) {
            providers.push((draft.provider.clone(), draft.provider.clone().into()));
        }
        let selected = providers.iter().position(|(id, _)| *id == draft.provider).map(IndexPath::new);
        let labels: Choices = providers.iter().map(|(_, label)| label.clone()).collect();
        let provider = cx.new(|cx| SelectState::new(labels, selected, window, cx));

        let mut field = |placeholder: &str, value: Option<&str>, masked: bool| {
            let placeholder = placeholder.to_string();
            let value = value.unwrap_or_default().to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked).default_value(value))
        };
        let name = field("netra", Some(&draft.name), false);
        let model = field("deepseek/deepseek-v4-flash", Some(&draft.model), false);
        let base_url = field("https://api.example.com/v1", draft.base_url.as_deref(), false);
        let key_env = field(key_env_placeholder(&draft.provider), draft.api_key_env.as_deref(), false);
        let api_key = field("Leave empty to keep the current key", None, true);
        let description = field("What the agent should use it for", draft.description.as_deref(), false);

        let mut subscriptions = vec![cx.subscribe_in(&provider, window, |form, _, _: &SelectEvent<Choices>, window, cx| {
            let placeholder = key_env_placeholder(&form.provider_id(cx));
            form.key_env.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
            cx.notify();
        })];
        for input in [&name, &model, &base_url, &key_env, &api_key, &description] {
            subscriptions.push(cx.subscribe_in(input, window, |form, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => form.save(window, cx),
                _ => {}
            }));
        }

        Self {
            app,
            previous,
            providers,
            provider,
            name,
            model,
            base_url,
            key_env,
            api_key,
            description,
            error: None,
            busy: false,
            _subscriptions: subscriptions,
        }
    }

    fn provider_id(&self, cx: &App) -> String {
        let selected = self.provider.read(cx).selected_value();
        self.providers
            .iter()
            .find(|(_, label)| Some(label) == selected)
            .map(|(id, _)| id.clone())
            .unwrap_or_default()
    }

    fn entry(&self, cx: &App) -> InternEntry {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let optional = |input: &Entity<InputState>| Some(text(input)).filter(|value| !value.is_empty());
        InternEntry {
            name: text(&self.name),
            provider: self.provider_id(cx),
            model: text(&self.model),
            description: optional(&self.description),
            base_url: optional(&self.base_url),
            api_key_env: optional(&self.key_env),
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entry = self.entry(cx);
        if self.busy || !is_valid(&entry) {
            return;
        }
        let path = match settings_file() {
            Ok(path) => path,
            Err(error) => {
                self.error = Some(error);
                cx.notify();
                return;
            }
        };
        let previous = self.previous.clone();
        let api_key = self.api_key.read(cx).value().to_string();
        let key_env = key_env(&entry);
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = runtime::blocking(move || save_at(&path, &entry, previous.as_deref())).await;
            this.update_in(cx, |form, window, cx| {
                form.busy = false;
                match result {
                    Ok(()) => {
                        if let Some(env) = key_env {
                            form.app.update(cx, |app, cx| app.save_intern_key(env, api_key, cx));
                        }
                        window.close_dialog(cx);
                        cx.emit(Saved);
                    }
                    Err(error) => form.error = Some(error),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn key_env_placeholder(provider: &str) -> &'static str {
    match preset_key_env(provider) {
        "" => "MY_PROVIDER_API_KEY",
        key => key,
    }
}

fn labeled(label: impl Into<SharedString>, control: impl IntoElement, palette: Palette) -> AnyElement {
    v_flex()
        .gap_1()
        .child(div().text_sm().text_color(palette.secondary).child(label.into()))
        .child(control)
        .into_any_element()
}

impl Render for InternForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let entry = self.entry(cx);
        let ready = !self.busy && is_valid(&entry);
        let key_label = match key_env(&entry) {
            Some(env) => format!("API key ({env})"),
            None => "API key".to_string(),
        };
        v_flex()
            .gap_3()
            .pb_1()
            .child(labeled("Name", Input::new(&self.name).small(), palette))
            .child(labeled("Provider", Select::new(&self.provider).small(), palette))
            .child(labeled("Model", Input::new(&self.model).small(), palette))
            .when(entry.provider == CUSTOM, |form| {
                form.child(labeled("Base URL", Input::new(&self.base_url).small(), palette))
            })
            .child(labeled("Key variable", Input::new(&self.key_env).small(), palette))
            .child(labeled(key_label, Input::new(&self.api_key).small().mask_toggle(), palette))
            .child(labeled("Description", Input::new(&self.description).small(), palette))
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

/// Opens the add/edit sheet, prefilled with `draft`.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(provider: &str) -> InternEntry {
        InternEntry { name: "netra".into(), provider: provider.into(), model: "m".into(), ..Default::default() }
    }

    #[test]
    fn key_env_prefers_the_override() {
        assert_eq!(key_env(&entry("deepseek")).as_deref(), Some("DEEPSEEK_API_KEY"));
        let custom = InternEntry { api_key_env: Some(" MY_KEY ".into()), ..entry("deepseek") };
        assert_eq!(key_env(&custom).as_deref(), Some("MY_KEY"));
        assert_eq!(key_env(&entry("custom")), None);
        assert_eq!(key_env(&entry("unknown")), None);
    }

    #[test]
    fn validation_requires_name_model_and_custom_endpoint() {
        assert!(is_valid(&entry("openai")));
        assert!(!is_valid(&InternEntry { name: "  ".into(), ..entry("openai") }));
        assert!(!is_valid(&InternEntry { model: String::new(), ..entry("openai") }));
        assert!(!is_valid(&entry("custom")));
        assert!(!is_valid(&InternEntry { base_url: Some("https://x/v1".into()), ..entry("custom") }));
        assert!(is_valid(&InternEntry {
            base_url: Some("https://x/v1".into()),
            api_key_env: Some("X_KEY".into()),
            ..entry("custom")
        }));
    }
}
