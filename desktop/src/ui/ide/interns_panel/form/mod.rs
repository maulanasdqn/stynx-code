mod presets;
mod view;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::component::{IndexPath, WindowExt as _};
use gpui_kit::{App, AppContext as _, Context, Entity, EventEmitter, SharedString, Subscription, Window};

use crate::application::interns::{InternEntry, save_at};
use crate::runtime;
use crate::state::app_state::AppState;
pub use presets::resolve_settings_path;
use presets::{PROVIDERS, is_valid, resolve_key_env, get_key_env_placeholder};
pub use view::open;

type Choices = Vec<SharedString>;

pub struct Saved;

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

struct FormInputs {
    name: Entity<InputState>,
    model: Entity<InputState>,
    base_url: Entity<InputState>,
    key_env: Entity<InputState>,
    api_key: Entity<InputState>,
    description: Entity<InputState>,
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
        let providers = build_providers(&draft.provider);
        let selected = providers.iter().position(|(id, _)| *id == draft.provider).map(IndexPath::new);
        let labels: Choices = providers.iter().map(|(_, label)| label.clone()).collect();
        let provider = cx.new(|cx| SelectState::new(labels, selected, window, cx));
        let inputs = Self::build_inputs(&draft, window, cx);

        let mut subscriptions = vec![Self::subscribe_provider(&provider, window, cx)];
        subscriptions.extend(Self::subscribe_inputs(&inputs, window, cx));
        let FormInputs { name, model, base_url, key_env, api_key, description } = inputs;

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

    fn build_inputs(draft: &InternEntry, window: &mut Window, cx: &mut Context<Self>) -> FormInputs {
        let mut field = |placeholder: &str, value: Option<&str>, masked: bool| {
            let placeholder = placeholder.to_string();
            let value = value.unwrap_or_default().to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked).default_value(value))
        };
        FormInputs {
            name: field("netra", Some(&draft.name), false),
            model: field("deepseek/deepseek-v4-flash", Some(&draft.model), false),
            base_url: field("https://api.example.com/v1", draft.base_url.as_deref(), false),
            key_env: field(get_key_env_placeholder(&draft.provider), draft.api_key_env.as_deref(), false),
            api_key: field("Leave empty to keep the current key", None, true),
            description: field("What the agent should use it for", draft.description.as_deref(), false),
        }
    }

    fn subscribe_provider(
        provider: &Entity<SelectState<Choices>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(provider, window, |form, _, _: &SelectEvent<Choices>, window, cx| {
            let placeholder = get_key_env_placeholder(&form.get_provider_id(cx));
            form.key_env.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
            cx.notify();
        })
    }

    fn subscribe_inputs(inputs: &FormInputs, window: &mut Window, cx: &mut Context<Self>) -> Vec<Subscription> {
        let mut subscriptions = Vec::new();
        let FormInputs { name, model, base_url, key_env, api_key, description } = inputs;
        for input in [name, model, base_url, key_env, api_key, description] {
            subscriptions.push(cx.subscribe_in(input, window, |form, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => form.save(window, cx),
                _ => {}
            }));
        }
        subscriptions
    }

    fn get_provider_id(&self, cx: &App) -> String {
        let selected = self.provider.read(cx).selected_value();
        self.providers
            .iter()
            .find(|(_, label)| Some(label) == selected)
            .map(|(id, _)| id.clone())
            .unwrap_or_default()
    }

    fn build_intern_entry(&self, cx: &App) -> InternEntry {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_string();
        let optional = |input: &Entity<InputState>| Some(text(input)).filter(|value| !value.is_empty());
        InternEntry {
            name: text(&self.name),
            provider: self.get_provider_id(cx),
            model: text(&self.model),
            description: optional(&self.description),
            base_url: optional(&self.base_url),
            api_key_env: optional(&self.key_env),
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entry = self.build_intern_entry(cx);
        if self.busy || !is_valid(&entry) {
            return;
        }
        let path = match resolve_settings_path() {
            Ok(path) => path,
            Err(error) => {
                self.error = Some(error);
                cx.notify();
                return;
            }
        };
        let previous = self.previous.clone();
        let api_key = self.api_key.read(cx).value().to_string();
        let key_env = resolve_key_env(&entry);
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = runtime::run_blocking(move || save_at(&path, &entry, previous.as_deref())).await;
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

fn build_providers(draft_provider: &str) -> Vec<(String, SharedString)> {
    let mut providers: Vec<(String, SharedString)> =
        PROVIDERS.iter().map(|preset| (preset.id.to_string(), preset.label.into())).collect();
    if !providers.iter().any(|(id, _)| *id == draft_provider) {
        providers.push((draft_provider.to_string(), draft_provider.to_string().into()));
    }
    providers
}
