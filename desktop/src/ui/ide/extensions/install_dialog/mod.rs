mod entry;
mod view;

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, ParentElement as _, SharedString,
    Subscription, Window, px,
};

use crate::application::mcp::config;
use crate::domain::ide_mcp::{McpInput, McpListing, McpPlan};
use crate::runtime;
use entry::{build_mcp_entry, list_missing_inputs};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Workspace,
    User,
}

impl Scope {
    fn id(self) -> &'static str {
        match self {
            Self::Workspace => "workspace",
            Self::User => "user",
        }
    }

    fn destination(self) -> &'static str {
        match self {
            Self::Workspace => "Saved to .mcp.json in this workspace.",
            Self::User => "Saved to ~/.claude/mcp.json for all workspaces.",
        }
    }
}

pub struct Installed;

struct Field {
    input: McpInput,
    state: Entity<InputState>,
}

pub struct McpInstallForm {
    description: SharedString,
    plan: McpPlan,
    workspace: PathBuf,
    name: Entity<InputState>,
    fields: Vec<Field>,
    scope: Scope,
    error: Option<String>,
    busy: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<Installed> for McpInstallForm {}

impl McpInstallForm {
    fn new(listing: &McpListing, plan: McpPlan, workspace: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).default_value(listing.name.clone()));
        let fields: Vec<Field> = plan
            .inputs
            .iter()
            .map(|input| Field {
                state: cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(input.key.clone())
                        .masked(input.secret)
                        .default_value(input.default.clone().unwrap_or_default())
                }),
                input: input.clone(),
            })
            .collect();
        let subscriptions = std::iter::once(&name)
            .chain(fields.iter().map(|field| &field.state))
            .map(|state| {
                cx.subscribe_in(state, window, |form, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => cx.notify(),
                    InputEvent::PressEnter { .. } => form.install(window, cx),
                    _ => {}
                })
            })
            .collect();
        Self {
            description: listing.description.clone().into(),
            plan,
            workspace,
            name,
            fields,
            scope: Scope::Workspace,
            error: None,
            busy: false,
            _subscriptions: subscriptions,
        }
    }

    fn build_values(&self, cx: &App) -> HashMap<String, String> {
        self.fields
            .iter()
            .map(|field| (field.input.key.clone(), field.state.read(cx).value().to_string()))
            .collect()
    }

    fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self.build_values(cx);
        let name = self.name.read(cx).value().trim().to_string();
        if self.busy || name.is_empty() || !list_missing_inputs(&self.plan, &values).is_empty() {
            return;
        }
        let entry = build_mcp_entry(&self.plan, &values);
        let scope = self.scope;
        let workspace = self.workspace.clone();
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = runtime::run_blocking(move || config::install(scope.id(), &workspace, &name, &entry)).await;
            this.update_in(cx, |form, window, cx| {
                form.busy = false;
                match result {
                    Ok(()) => {
                        window.close_dialog(cx);
                        cx.emit(Installed);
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

pub fn open(
    listing: &McpListing,
    plan: McpPlan,
    workspace: PathBuf,
    window: &mut Window,
    cx: &mut App,
) -> Entity<McpInstallForm> {
    let form = cx.new(|cx| McpInstallForm::new(listing, plan, workspace, window, cx));
    let name = form.read(cx).name.clone();
    name.update(cx, |state, cx| state.focus(window, cx));
    let title: SharedString = format!("Install {}", listing.title).into();
    let content = form.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(480.))
            .title(title.clone())
            .child(content.clone())
    });
    form
}
