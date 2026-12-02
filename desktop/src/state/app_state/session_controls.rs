use gpui_kit::Context;

use crate::application::session::list_interns;
use crate::runtime;

use super::{AppState, ModeChoice};

impl AppState {
    pub fn refresh_sessions(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else { return };
        cx.spawn(async move |this, cx| {
            let Ok(list) = runtime::spawn(async move { session.list_sessions().await }).await
            else {
                return;
            };
            this.update(cx, |app, cx| {
                app.sessions = list;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn delete_session(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(session) = self.session.clone() else { return };
        cx.spawn(async move |this, cx| {
            let _ = runtime::spawn(async move { session.delete_session(&id).await }).await;
            this.update(cx, |app, cx| app.refresh_sessions(cx)).ok();
        })
        .detach();
    }

    pub fn set_mode(&mut self, mode: ModeChoice, cx: &mut Context<Self>) {
        self.mode = mode;
        if let Some(session) = &self.session {
            session.set_mode(mode.permission_mode());
        }
        cx.notify();
    }

    pub fn on_mode_changed(&mut self, mode: &str, cx: &mut Context<Self>) {
        let mode = match mode {
            "Plan" => ModeChoice::Plan,
            "Bypass" => ModeChoice::Bypass,
            "Auto-accept" => ModeChoice::Auto,
            _ => ModeChoice::Normal,
        };
        self.mode = mode;
        cx.notify();
    }

    pub fn set_thinking(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.thinking = enabled;
        if let Some(session) = &self.session {
            session.set_thinking(enabled);
        }
        cx.notify();
    }

    pub fn set_model(&mut self, model: &str, cx: &mut Context<Self>) {
        let model = model.trim();
        if model.is_empty() {
            return;
        }
        let Some(session) = &self.session else { return };
        let id = session.set_model(model);
        if let Some(info) = &mut self.session_settings {
            info.model_id = id;
        }
        cx.notify();
    }

    pub fn save_intern_key(&mut self, env_name: String, value: String, cx: &mut Context<Self>) {
        let value = value.trim().to_string();
        if value.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let saved = runtime::run_blocking(move || {
                stynx_agent::save_provider_key(&env_name, &value)
                    .map_err(|error| error.to_string())?;
                Ok(list_interns())
            })
            .await;
            this.update(cx, |app, cx| match saved {
                Ok(interns) => {
                    app.interns = interns;
                    cx.notify();
                }
                Err(error) => app.set_status(format!("Key not saved: {error}"), cx),
            })
            .ok();
        })
        .detach();
    }

    pub fn refresh_main_providers(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let Ok(providers) = runtime::run_blocking(|| Ok(stynx_agent::list_main_providers())).await else {
                return;
            };
            this.update(cx, |app, cx| app.apply_main_providers(providers, cx)).ok();
        })
        .detach();
    }

    fn apply_main_providers(&mut self, providers: Vec<String>, cx: &mut Context<Self>) {
        if let Some(settings) = &mut self.session_settings {
            settings.main_providers = providers;
        }
        self.interns = list_interns();
        cx.notify();
    }

    pub fn refresh_interns(&mut self, cx: &mut Context<Self>) {
        self.interns = list_interns();
        cx.notify();
    }
}
