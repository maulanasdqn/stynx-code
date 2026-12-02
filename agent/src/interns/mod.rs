use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use crate::permission::ConfigAwarePermissionChecker;
use stynx_providers::OpenAiProvider;
use stynx_tools::ToolRegistry;

use crate::agent_tool::InternTool;
use crate::intern_registry::InternRegistry;

mod environment;
mod resolution;

pub use resolution::resolve_main_intern_candidates;

use resolution::resolve_interns;

const INTERN_TOOLS: &[&str] = &[
    "bash", "read", "file_write", "file_edit", "glob", "grep",
];

struct ResolvedIntern {
    name: String,
    provider_label: String,
    description: String,
    base_url: String,
    api_key: String,
    model: String,
}

pub fn build_intern_tools(
    config: &stynx_core::config::Settings,
    sub_registry: &Arc<ToolRegistry>,
    permission: &Arc<ConfigAwarePermissionChecker>,
    mode_flag: &Arc<AtomicU8>,
    hooks: &stynx_core::config::HooksConfig,
    intern_registry: &Arc<InternRegistry>,
) -> Vec<Arc<InternTool>> {
    let resolved = resolve_interns(config);
    let tool_registry = Arc::new(sub_registry.copy_with_only(INTERN_TOOLS));

    let mut out: Vec<Arc<InternTool>> = Vec::new();
    let mut seen_tool_names: std::collections::HashSet<String> = std::collections::HashSet::new();

    for r in resolved {
        let tool_name = sanitize_tool_name(&format!("delegate_to_{}", r.name));
        if !seen_tool_names.insert(tool_name.clone()) {
            tracing::warn!(name = %r.name, "duplicate intern name, skipping");
            continue;
        }

        let intern_provider: Arc<dyn stynx_core::Provider> = Arc::new(
            OpenAiProvider::new(&r.provider_label, r.base_url.clone(), r.api_key.clone(), &r.model)
                .with_dialect(stynx_providers::catalog::find_dialect(&r.provider_label)),
        );

        eprintln!(
            "  \x1b[2m· intern ready: {name} ({provider} / {model})\x1b[0m",
            name = r.name, provider = r.provider_label, model = r.model,
        );

        out.push(Arc::new(
            InternTool::new(
                intern_provider,
                tool_registry.clone(),
                permission.clone(),
                mode_flag.clone(),
                hooks.clone(),
                r.name.clone(),
                tool_name,
                r.description.clone(),
            ).with_intern_registry(intern_registry.clone()),
        ));
    }
    out
}

fn build_tool_description(name: &str, model: &str) -> String {
    format!(
        "Hand off a focused, well-scoped subtask to the '{name}' intern (model: {model}). \
The intern has bash/read/file_write/file_edit/glob/grep available but cannot spawn further sub-agents. \
Use this for grunt work — boilerplate, mechanical refactors, gathering data, drafting code that you'll review. \
Provide explicit acceptance criteria. Returns the intern's summary + output."
    )
}

fn sanitize_tool_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.len() > 64 { out.truncate(64); }
    out
}
