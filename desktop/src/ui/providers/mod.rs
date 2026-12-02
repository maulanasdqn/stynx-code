mod actions;
mod detail;
mod fields;
mod list;
mod monogram;

use std::collections::HashMap;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::h_flex;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    Window, px,
};
use stynx_agent::{KeySource, ProviderStatus};

use crate::application::providers::load_statuses;
use crate::runtime;
use crate::state::app_state::AppState;
use crate::ui::theme;

const DIALOG_WIDTH: f32 = 960.;
const BODY_HEIGHT: f32 = 600.;

pub enum Probe {
    Idle,
    Running,
    Passed { count: usize },
    Failed { message: String },
}

pub enum Feedback {
    Done(String),
    Failed(String),
}

pub struct ProviderDialog {
    app: Entity<AppState>,
    statuses: Vec<ProviderStatus>,
    selected: Option<&'static str>,
    wanted: Option<String>,
    search: Entity<InputState>,
    api_key: Entity<InputState>,
    base_url: Entity<InputState>,
    model: Entity<InputState>,
    is_enabled: bool,
    fetched: HashMap<&'static str, Vec<String>>,
    probe: Probe,
    is_busy: bool,
    needs_sync: bool,
    feedback: Option<Feedback>,
    _subscriptions: Vec<Subscription>,
}

pub struct OpenRequest {
    pub app: Entity<AppState>,
    pub selected: Option<String>,
}

pub fn open(request: OpenRequest, window: &mut Window, cx: &mut App) {
    let content = cx.new(|cx| ProviderDialog::new(request, window, cx));
    window.open_dialog(cx, move |dialog, _, _| dialog.w(px(DIALOG_WIDTH)).title("AI providers").child(content.clone()));
}

impl ProviderDialog {
    fn new(request: OpenRequest, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let OpenRequest { app, selected: wanted } = request;
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search providers"));
        let api_key = cx.new(|cx| InputState::new(window, cx).masked(true));
        let base_url = cx.new(|cx| InputState::new(window, cx));
        let model = cx.new(|cx| InputState::new(window, cx).placeholder("Model id"));
        let mut subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.subscribe_in(&search, window, |_, _, _: &InputEvent, _, cx| cx.notify()),
        ];
        for input in [&api_key, &base_url, &model] {
            subscriptions.push(cx.subscribe_in(input, window, |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter { .. } => this.save(cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }));
        }
        let mut this = Self {
            app,
            statuses: Vec::new(),
            selected: None,
            wanted,
            search,
            api_key,
            base_url,
            model,
            is_enabled: false,
            fetched: HashMap::new(),
            probe: Probe::Idle,
            is_busy: false,
            needs_sync: false,
            feedback: None,
            _subscriptions: subscriptions,
        };
        this.refresh_statuses(cx);
        this
    }

    fn refresh_statuses(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let statuses = runtime::run_blocking(load_statuses).await;
            this.update(cx, |this, cx| this.apply_loaded(statuses, cx)).ok();
        })
        .detach();
    }

    fn apply_loaded(&mut self, statuses: Result<Vec<ProviderStatus>, String>, cx: &mut Context<Self>) {
        match statuses {
            Ok(statuses) => {
                self.statuses = statuses;
                self.needs_sync = true;
            }
            Err(error) => self.feedback = Some(Feedback::Failed(error)),
        }
        cx.notify();
    }

    fn apply_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let main = self.find_main_label(cx);
        let wanted = self.wanted.take().or_else(|| self.selected.map(str::to_string)).or(main);
        let id = wanted
            .and_then(|wanted| self.find_status(&wanted))
            .or_else(|| self.statuses.first())
            .map(|status| status.spec.id);
        if let Some(id) = id {
            self.activate(id);
        }
        self.sync_inputs(window, cx);
        cx.notify();
    }

    fn find_status(&self, id: &str) -> Option<&ProviderStatus> {
        self.statuses.iter().find(|status| status.spec.id.eq_ignore_ascii_case(id))
    }

    fn selected_status(&self) -> Option<&ProviderStatus> {
        self.selected.and_then(|id| self.find_status(id))
    }

    fn find_main_label(&self, cx: &App) -> Option<String> {
        self.app.read(cx).session_settings().map(|settings| settings.current_provider.clone())
    }

    fn activate(&mut self, id: &'static str) {
        if self.selected != Some(id) {
            self.probe = Probe::Idle;
            self.feedback = None;
            self.selected = Some(id);
        }
    }

    fn select(&mut self, id: &'static str, cx: &mut Context<Self>) {
        self.wanted = Some(id.to_string());
        self.needs_sync = true;
        cx.notify();
    }

    fn sync_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(status) = self.selected_status().cloned() else { return };
        let key_hint = format_key_placeholder(&status);
        self.api_key.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_placeholder(key_hint, window, cx);
        });
        let base_url = status.endpoint.base_url.clone();
        self.base_url.update(cx, |input, cx| {
            input.set_value(base_url, window, cx);
            input.set_placeholder(status.spec.base_url_hint, window, cx);
        });
        let model = status.endpoint.model.clone();
        self.model.update(cx, |input, cx| input.set_value(model, window, cx));
        self.is_enabled = status.settings.is_enabled;
    }
}

fn format_key_placeholder(status: &ProviderStatus) -> String {
    let key_env = &status.endpoint.key_env;
    match status.key_source {
        KeySource::Saved | KeySource::Environment => "A key is set. Paste a new key to replace it.".into(),
        _ => format!("Paste your {key_env}"),
    }
}

impl Render for ProviderDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.needs_sync {
            self.needs_sync = false;
            let this = cx.entity();
            window.defer(cx, move |window, cx| this.update(cx, |this, cx| this.apply_selection(window, cx)));
        }
        let palette = *theme::get_palette(cx);
        h_flex()
            .h(px(BODY_HEIGHT))
            .items_stretch()
            .rounded(px(12.))
            .border_1()
            .border_color(palette.separator)
            .overflow_hidden()
            .child(self.render_list(cx))
            .child(self.render_detail(cx))
    }
}
