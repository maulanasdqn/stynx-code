use std::collections::HashMap;
use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::domain::ide_mcp::{McpEntry, McpPlan};

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{([^}]+)\}").expect("placeholder pattern is valid"));

fn replace_placeholders(template: &str, values: &HashMap<String, String>) -> String {
    PLACEHOLDER
        .replace_all(template, |caps: &Captures| values.get(&caps[1]).cloned().unwrap_or_default())
        .into_owned()
}

pub(super) fn build_mcp_entry(plan: &McpPlan, values: &HashMap<String, String>) -> McpEntry {
    let env = plan
        .inputs
        .iter()
        .filter(|input| input.target == "env")
        .filter_map(|input| {
            let value = values.get(&input.key)?.trim();
            (!value.is_empty()).then(|| (input.key.clone(), value.to_string()))
        })
        .collect();
    McpEntry { command: plan.command.clone(), args: plan.args.iter().map(|arg| replace_placeholders(arg, values)).collect(), env }
}

pub(super) fn list_missing_inputs<'a>(plan: &'a McpPlan, values: &HashMap<String, String>) -> Vec<&'a str> {
    plan.inputs
        .iter()
        .filter(|input| input.required && values.get(&input.key).is_none_or(|value| value.trim().is_empty()))
        .map(|input| input.label.as_str())
        .collect()
}

pub(super) fn format_preview(plan: &McpPlan, values: &HashMap<String, String>) -> String {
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
    let entry = build_mcp_entry(plan, &shown);
    entry
        .env
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .chain(std::iter::once(entry.command))
        .chain(entry.args)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ide_mcp::McpInput;

    fn build_input(key: &str, target: &str, required: bool, secret: bool) -> McpInput {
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

    fn build_plan() -> McpPlan {
        McpPlan {
            kind: "npm".into(),
            command: "npx".into(),
            args: vec!["-y".into(), "@acme/mcp@1.0.0".into(), "--root".into(), "{root}".into(), "{}".into(), "x-{unknown}".into()],
            inputs: vec![
                build_input("API_TOKEN", "env", true, true),
                build_input("REGION", "env", false, false),
                build_input("root", "arg", true, false),
            ],
        }
    }

    fn build_values(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn test_entry_fills_args_and_keeps_only_set_env_inputs() {
        let entry = build_mcp_entry(&build_plan(), &build_values(&[("API_TOKEN", "  secret  "), ("REGION", "   "), ("root", "/srv")]));
        assert_eq!(entry.command, "npx");
        assert_eq!(entry.args, ["-y", "@acme/mcp@1.0.0", "--root", "/srv", "{}", "x-"]);
        assert_eq!(entry.env.len(), 1);
        assert_eq!(entry.env["API_TOKEN"], "secret");
    }

    #[test]
    fn test_remote_header_templates_are_filled() {
        let plan = McpPlan {
            kind: "remote".into(),
            command: "npx".into(),
            args: vec!["-y".into(), "mcp-remote".into(), "https://x".into(), "--header".into(), "Authorization: Bearer {token}".into()],
            inputs: vec![build_input("token", "arg", true, true)],
        };
        let entry = build_mcp_entry(&plan, &build_values(&[("token", "abc")]));
        assert_eq!(entry.args[4], "Authorization: Bearer abc");
        assert!(entry.env.is_empty());
    }

    #[test]
    fn test_required_inputs_must_not_be_blank() {
        let plan = build_plan();
        assert_eq!(list_missing_inputs(&plan, &build_values(&[])), ["API_TOKEN", "root"]);
        assert_eq!(list_missing_inputs(&plan, &build_values(&[("API_TOKEN", " "), ("root", "/srv")])), ["API_TOKEN"]);
        assert!(list_missing_inputs(&plan, &build_values(&[("API_TOKEN", "t"), ("root", "/srv")])).is_empty());
    }

    #[test]
    fn test_preview_masks_secrets_and_names_blank_inputs() {
        let shown = format_preview(&build_plan(), &build_values(&[("API_TOKEN", "secret"), ("root", "/srv")]));
        assert_eq!(shown, "API_TOKEN=•••• REGION=<REGION> npx -y @acme/mcp@1.0.0 --root /srv {} x-");
        let blank = format_preview(&build_plan(), &build_values(&[]));
        assert!(blank.starts_with("API_TOKEN=<API_TOKEN> REGION=<REGION> npx"));
        assert!(blank.contains("--root <root>"));
    }
}
