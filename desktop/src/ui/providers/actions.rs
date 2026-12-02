use gpui_kit::{App, Context, Window};

use super::{Feedback, Probe, ProviderDialog};
use crate::application::providers::{
    ConnectionProbe, ProviderDraft, disconnect, fetch_models, save_draft, select_main_provider,
};
use crate::runtime;
use crate::ui::dialogs::confirm_destructive;

struct ProbeOutcome {
    id: &'static str,
    result: Result<Vec<String>, String>,
}

impl ProviderDialog {
    fn build_draft(&self, cx: &App) -> ProviderDraft {
        let text = |input: &gpui_kit::Entity<gpui_kit::component::input::InputState>| {
            input.read(cx).value().trim().to_string()
        };
        ProviderDraft {
            api_key: text(&self.api_key),
            base_url: text(&self.base_url),
            model: text(&self.model),
            is_enabled: self.is_enabled,
        }
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        let Some(status) = self.selected_status().cloned() else { return };
        if self.is_busy {
            return;
        }
        let draft = self.build_draft(cx);
        let label = status.spec.label;
        self.is_busy = true;
        self.feedback = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run_blocking(move || save_draft(&status, &draft)).await;
            this.update(cx, |this, cx| {
                this.is_busy = false;
                this.feedback = Some(match result {
                    Ok(()) => Feedback::Done(format!("Saved the settings of {label}.")),
                    Err(error) => Feedback::Failed(error),
                });
                this.refresh_everywhere(cx);
            })
            .ok();
        })
        .detach();
    }

    fn refresh_everywhere(&mut self, cx: &mut Context<Self>) {
        self.refresh_statuses(cx);
        self.app.update(cx, |app, cx| app.refresh_main_providers(cx));
        cx.notify();
    }

    pub(super) fn test_connection(&mut self, cx: &mut Context<Self>) {
        let Some(status) = self.selected_status() else { return };
        let typed_key = self.api_key.read(cx).value().trim().to_string();
        let typed_url = self.base_url.read(cx).value().trim().to_string();
        let api_key = Some(typed_key).filter(|key| !key.is_empty()).or_else(|| status.endpoint.api_key.clone());
        let base_url = Some(typed_url).filter(|url| !url.is_empty()).unwrap_or_else(|| status.endpoint.base_url.clone());
        let probe = ConnectionProbe { spec: status.spec, base_url, api_key };
        let id = status.spec.id;
        self.probe = Probe::Running;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(fetch_models(probe)).await;
            this.update(cx, |this, cx| this.finish_probe(ProbeOutcome { id, result }, cx)).ok();
        })
        .detach();
    }

    fn finish_probe(&mut self, outcome: ProbeOutcome, cx: &mut Context<Self>) {
        let ProbeOutcome { id, result } = outcome;
        let probe = match result {
            Ok(models) => {
                let count = models.len();
                self.fetched.insert(id, models);
                Probe::Passed { count }
            }
            Err(message) => Probe::Failed { message },
        };
        if self.selected == Some(id) {
            self.probe = probe;
        }
        cx.notify();
    }

    pub(super) fn select_as_main(&mut self, cx: &mut Context<Self>) {
        let Some(status) = self.selected_status() else { return };
        let id = status.spec.id;
        let label = status.spec.label;
        self.app.update(cx, |app, cx| app.select_provider(id.to_string(), cx));
        cx.spawn(async move |this, cx| {
            let result = runtime::run_blocking(move || select_main_provider(id)).await;
            this.update(cx, |this, cx| {
                this.feedback = Some(match result {
                    Ok(()) => Feedback::Done(format!("{label} is now the main agent. A new session started.")),
                    Err(error) => Feedback::Failed(error),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn set_enabled(&mut self, is_enabled: bool, cx: &mut Context<Self>) {
        self.is_enabled = is_enabled;
        self.save(cx);
    }

    pub(super) fn confirm_disconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(status) = self.selected_status().cloned() else { return };
        let this = cx.entity();
        let title = format!("Disconnect {}?", status.spec.label);
        let detail = format!(
            "This removes {} from ~/.stynx/keys.json and turns the provider off. A key in your shell environment stays.",
            status.endpoint.key_env
        );
        confirm_destructive(window, cx, &title, &detail, "Disconnect", move |cx| {
            this.update(cx, |this, cx| this.disconnect(status.clone(), cx))
        });
    }

    fn disconnect(&mut self, status: stynx_agent::ProviderStatus, cx: &mut Context<Self>) {
        let label = status.spec.label;
        cx.spawn(async move |this, cx| {
            let result = runtime::run_blocking(move || disconnect(&status)).await;
            this.update(cx, |this, cx| {
                this.feedback = Some(match result {
                    Ok(()) => Feedback::Done(format!("Disconnected {label}.")),
                    Err(error) => Feedback::Failed(error),
                });
                this.refresh_everywhere(cx);
            })
            .ok();
        })
        .detach();
    }
}
