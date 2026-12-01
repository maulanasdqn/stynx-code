mod card;
mod form;
mod rows;
mod view;

use gpui_kit::{Context, Entity, Subscription, Task, Window};

use crate::application::interns::{InternEntry, delete_at, list_at};
use crate::runtime;
use crate::state::app_state::{AppEvent, AppState};
use form::{Saved, resolve_settings_path};

pub struct InternsPanel {
    app: Entity<AppState>,
    configs: Vec<InternEntry>,
    error: Option<String>,
    pending_reload: bool,
    _load: Option<Task<()>>,
    _form: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl InternsPanel {
    pub fn new(app: Entity<AppState>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.subscribe(&app, |panel, _, event: &AppEvent, cx| match event {
                AppEvent::SessionStarted { .. } => {
                    panel.pending_reload = false;
                    cx.notify();
                }
            }),
        ];
        let mut panel = Self {
            app,
            configs: Vec::new(),
            error: None,
            pending_reload: false,
            _load: None,
            _form: None,
            _subscriptions: subscriptions,
        };
        panel.load(cx);
        panel
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self._load = Some(cx.spawn(async move |this, cx| {
            let configs = runtime::run_blocking(|| list_at(&resolve_settings_path()?)).await;
            this.update(cx, |panel, cx| {
                match configs {
                    Ok(configs) => {
                        panel.configs = configs;
                        panel.error = None;
                    }
                    Err(error) => panel.error = Some(error),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.app.update(cx, |app, cx| app.refresh_interns(cx));
        self.load(cx);
    }

    fn on_interns_changed(&mut self, cx: &mut Context<Self>) {
        self.pending_reload = true;
        self.refresh(cx);
    }

    fn open_form(&mut self, draft: InternEntry, previous: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let form = form::open(self.app.clone(), draft, previous, window, cx);
        self._form = Some(cx.subscribe(&form, |panel, _, _: &Saved, cx| panel.on_interns_changed(cx)));
    }

    fn delete(&mut self, name: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = runtime::run_blocking(move || delete_at(&resolve_settings_path()?, &name)).await;
            this.update(cx, |panel, cx| match result {
                Ok(()) => panel.on_interns_changed(cx),
                Err(error) => {
                    panel.error = Some(error);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn restart_agent(&mut self, cx: &mut Context<Self>) {
        self.app.update(cx, |app, cx| {
            let Some(info) = app.session_settings() else { return };
            let workspace = Some(info.workspace_path.clone());
            let provider = Some(info.current_provider.clone());
            app.open_workspace(workspace, provider, cx);
        });
    }
}
