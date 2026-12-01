use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;

use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use regex::{Captures, Regex};

use crate::application::mcp::config;
use crate::domain::ide_mcp::{McpEntry, McpInput, McpListing, McpPlan};
use crate::runtime;
use crate::ui::theme::{self, Palette};

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{([^}]+)\}").expect("placeholder pattern is valid"));

fn fill(template: &str, values: &HashMap<String, String>) -> String {
    PLACEHOLDER
        .replace_all(template, |caps: &Captures| values.get(&caps[1]).cloned().unwrap_or_default())
        .into_owned()
}

/// The config entry for `plan`: `{key}` placeholders in the arguments take
/// the raw input values, and env-targeted inputs become variables when set.
fn build_entry(plan: &McpPlan, values: &HashMap<String, String>) -> McpEntry {
    let env = plan
        .inputs
        .iter()
        .filter(|input| input.target == "env")
        .filter_map(|input| {
            let value = values.get(&input.key)?.trim();
            (!value.is_empty()).then(|| (input.key.clone(), value.to_string()))
        })
        .collect();
    McpEntry { command: plan.command.clone(), args: plan.args.iter().map(|arg| fill(arg, values)).collect(), env }
}

/// Labels of the required inputs that are still blank.
fn missing_inputs<'a>(plan: &'a McpPlan, values: &HashMap<String, String>) -> Vec<&'a str> {
    plan.inputs
        .iter()
        .filter(|input| input.required && values.get(&input.key).is_none_or(|value| value.trim().is_empty()))
        .map(|input| input.label.as_str())
        .collect()
}

/// The command line the entry will run, with secrets masked and blank
/// inputs shown as `<key>`.
fn preview(plan: &McpPlan, values: &HashMap<String, String>) -> String {
    let shown: HashMap<String, String> = plan
        .inputs
        .iter()
        .map(|input| {
            let value = values.get(&input.key).map(String::as_str).unwrap_or_default();
            let display = match value {
                "" => format!("<{}>", input.key),
                _ if input.secret => "••••".to_string(),
                _ => value.to_string(),
            };
            (input.key.clone(), display)
        })
        .collect();
    let entry = build_entry(plan, &shown);
    entry
        .env
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .chain(std::iter::once(entry.command))
        .chain(entry.args)
        .collect::<Vec<_>>()
        .join(" ")
}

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

/// Emitted once the server was written to its config file.
pub struct Installed;

struct Field {
    input: McpInput,
    state: Entity<InputState>,
}

/// The install sheet for one registry listing: server name, scope and one
/// field per input the listing's plan asks for.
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

    fn values(&self, cx: &App) -> HashMap<String, String> {
        self.fields
            .iter()
            .map(|field| (field.input.key.clone(), field.state.read(cx).value().to_string()))
            .collect()
    }

    fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self.values(cx);
        let name = self.name.read(cx).value().trim().to_string();
        if self.busy || name.is_empty() || !missing_inputs(&self.plan, &values).is_empty() {
            return;
        }
        let entry = build_entry(&self.plan, &values);
        let scope = self.scope;
        let workspace = self.workspace.clone();
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = runtime::blocking(move || config::install(scope.id(), &workspace, &name, &entry)).await;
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

fn render_field(field: &Field, palette: Palette) -> AnyElement {
    let input = &field.input;
    labeled(if input.required { format!("{} *", input.label) } else { input.label.clone() }, palette)
        .when(!input.description.is_empty(), |column| {
            column.child(div().text_xs().text_color(palette.tertiary).child(input.description.clone()))
        })
        .child(Input::new(&field.state).small().when(input.secret, |input| input.mask_toggle()))
        .into_any_element()
}

fn labeled(label: impl Into<SharedString>, palette: Palette) -> gpui_kit::Div {
    v_flex().gap_1().child(div().text_sm().text_color(palette.secondary).child(label.into()))
}

impl Render for McpInstallForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = *theme::palette(cx);
        let values = self.values(cx);
        let missing = missing_inputs(&self.plan, &values).join(", ");
        let named = !self.name.read(cx).value().trim().is_empty();
        let ready = !self.busy && named && missing.is_empty();
        let scope = self.scope;
        v_flex()
            .gap_3()
            .pb_1()
            .when(!self.description.is_empty(), |form| {
                form.child(div().text_sm().text_color(palette.secondary).child(self.description.clone()))
            })
            .child(labeled("Name", palette).child(Input::new(&self.name).small()))
            .child(
                labeled("Scope", palette).child(
                    ButtonGroup::new("mcp-scope")
                        .small()
                        .outline()
                        .w_full()
                        .child(
                            Button::new("mcp-scope-workspace")
                                .flex_1()
                                .label("This workspace")
                                .selected(scope == Scope::Workspace),
                        )
                        .child(
                            Button::new("mcp-scope-user")
                                .flex_1()
                                .label("All workspaces")
                                .selected(scope == Scope::User),
                        )
                        .on_click(cx.listener(|form, selected: &Vec<usize>, _, cx| {
                            form.scope = if selected.contains(&1) { Scope::User } else { Scope::Workspace };
                            cx.notify();
                        })),
                ),
            )
            .children(self.fields.iter().map(|field| render_field(field, palette)))
            .child(
                div()
                    .px_2p5()
                    .py_2()
                    .rounded(px(8.))
                    .bg(palette.hover)
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_xs()
                    .text_color(palette.secondary)
                    .child(preview(&self.plan, &values)),
            )
            .child(div().text_xs().text_color(palette.tertiary).child(scope.destination()))
            .when(!missing.is_empty(), |form| {
                form.child(div().text_xs().text_color(palette.orange).child(format!("Required: {missing}")))
            })
            .when_some(self.error.clone(), |form, error| {
                form.child(div().text_sm().text_color(palette.red).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("mcp-install-cancel")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("mcp-install-confirm")
                            .primary()
                            .label(if self.busy { "Installing…" } else { "Install" })
                            .loading(self.busy)
                            .disabled(!ready)
                            .on_click(cx.listener(|form, _, window, cx| form.install(window, cx))),
                    ),
            )
    }
}

/// Opens the install sheet for `listing`, which must carry a plan.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn input(key: &str, target: &str, required: bool, secret: bool) -> McpInput {
        McpInput {
            key: key.into(),
            label: key.into(),
            description: String::new(),
            required,
            secret,
            default: None,
            target: target.into(),
        }
    }

    fn plan() -> McpPlan {
        McpPlan {
            kind: "npm".into(),
            command: "npx".into(),
            args: vec!["-y".into(), "@acme/mcp@1.0.0".into(), "--root".into(), "{root}".into(), "{}".into(), "x-{unknown}".into()],
            inputs: vec![
                input("API_TOKEN", "env", true, true),
                input("REGION", "env", false, false),
                input("root", "arg", true, false),
            ],
        }
    }

    fn values(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn entry_fills_args_and_keeps_only_set_env_inputs() {
        let entry = build_entry(&plan(), &values(&[("API_TOKEN", "  secret  "), ("REGION", "   "), ("root", "/srv")]));
        assert_eq!(entry.command, "npx");
        assert_eq!(entry.args, ["-y", "@acme/mcp@1.0.0", "--root", "/srv", "{}", "x-"]);
        assert_eq!(entry.env.len(), 1);
        assert_eq!(entry.env["API_TOKEN"], "secret");
    }

    #[test]
    fn remote_header_templates_are_filled() {
        let plan = McpPlan {
            kind: "remote".into(),
            command: "npx".into(),
            args: vec!["-y".into(), "mcp-remote".into(), "https://x".into(), "--header".into(), "Authorization: Bearer {token}".into()],
            inputs: vec![input("token", "arg", true, true)],
        };
        let entry = build_entry(&plan, &values(&[("token", "abc")]));
        assert_eq!(entry.args[4], "Authorization: Bearer abc");
        assert!(entry.env.is_empty());
    }

    #[test]
    fn required_inputs_must_not_be_blank() {
        let plan = plan();
        assert_eq!(missing_inputs(&plan, &values(&[])), ["API_TOKEN", "root"]);
        assert_eq!(missing_inputs(&plan, &values(&[("API_TOKEN", " "), ("root", "/srv")])), ["API_TOKEN"]);
        assert!(missing_inputs(&plan, &values(&[("API_TOKEN", "t"), ("root", "/srv")])).is_empty());
    }

    #[test]
    fn preview_masks_secrets_and_names_blank_inputs() {
        let shown = preview(&plan(), &values(&[("API_TOKEN", "secret"), ("root", "/srv")]));
        assert_eq!(shown, "API_TOKEN=•••• REGION=<REGION> npx -y @acme/mcp@1.0.0 --root /srv {} x-");
        let blank = preview(&plan(), &values(&[]));
        assert!(blank.starts_with("API_TOKEN=<API_TOKEN> REGION=<REGION> npx"));
        assert!(blank.contains("--root <root>"));
    }
}
