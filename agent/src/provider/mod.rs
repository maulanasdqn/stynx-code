use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use stynx_core::Provider;
use stynx_core::config::{InternConfig, Settings};
use stynx_providers::auth::Credential;
use stynx_providers::catalog::{CLAUDE_ID, ProviderSpec, list_provider_specs};
use stynx_providers::AnthropicProvider;

mod endpoint;
mod intern_catalog;
mod setup;
mod status;

pub use endpoint::{
    EndpointError, ProviderEndpoint, build_compatible_provider, is_connected, read_env, resolve_endpoint,
    resolve_intern_endpoint, validate_endpoint,
};
pub use intern_catalog::{InternSummary, list_interns, list_interns_current};
pub use setup::{SettingsFileError, save_main_provider, save_provider_settings};
pub(crate) use setup::{resolve_stynx_file, update_object_at};
pub use status::{KeySource, ProviderStatus, list_provider_statuses};

const MISSING_PROVIDER_MESSAGE: &str = "No provider is connected. Log in with `claude`, set ANTHROPIC_API_KEY, \
     or set the API key of another provider, such as OPENAI_API_KEY, GEMINI_API_KEY, or OPENROUTER_API_KEY.";

pub struct ResolvedProvider {
    pub provider: Arc<dyn Provider>,
    pub anthropic: Option<Arc<AnthropicProvider>>,
    pub label: String,
}

enum Candidate {
    Claude,
    Catalog(&'static ProviderSpec),
    Intern(InternConfig),
}

fn list_candidates(config: &Settings, is_claude_available: bool) -> Vec<(String, Candidate)> {
    let interns = crate::interns::resolve_main_intern_candidates(config);
    let configured: HashSet<String> = config.interns.iter().map(|intern| intern.name.clone()).collect();
    let (explicit, implicit): (Vec<_>, Vec<_>) = interns.into_iter().partition(|intern| configured.contains(&intern.name));

    let mut candidates: Vec<(String, Candidate)> = Vec::new();
    if is_claude_available {
        candidates.push((CLAUDE_ID.to_string(), Candidate::Claude));
    }
    candidates.extend(explicit.into_iter().map(|intern| (intern.name.clone(), Candidate::Intern(intern))));
    candidates.extend(list_connected_specs(config).map(|spec| (spec.id.to_string(), Candidate::Catalog(spec))));
    candidates.extend(implicit.into_iter().map(|intern| (intern.name.clone(), Candidate::Intern(intern))));

    let mut seen: HashSet<String> = HashSet::new();
    candidates.retain(|(label, _)| seen.insert(label.to_ascii_lowercase()));
    candidates
}

fn list_connected_specs(config: &Settings) -> impl Iterator<Item = &'static ProviderSpec> + '_ {
    list_provider_specs().filter(|spec| {
        let settings = config.providers.get(spec.id);
        is_connected(spec, &resolve_endpoint(spec, settings), settings)
    })
}

pub fn list_main_providers() -> Vec<String> {
    let config = stynx_core::config::load_config();
    let is_claude_available = stynx_providers::auth::resolve_credential().is_ok();
    list_main_providers_for(&config, is_claude_available)
}

pub fn list_main_providers_for(config: &Settings, is_claude_available: bool) -> Vec<String> {
    list_candidates(config, is_claude_available).into_iter().map(|(label, _)| label).collect()
}

fn find_configured_label(override_label: Option<&str>, config: &Settings) -> Option<String> {
    override_label
        .map(str::to_string)
        .or_else(|| std::env::var("STYNX_MAIN_PROVIDER").ok())
        .or_else(|| config.main_provider.clone())
        .map(|label| label.trim().to_string())
        .filter(|label| !label.is_empty())
}

fn pick_index(override_label: Option<&str>, config: &Settings, list: &[(String, Candidate)]) -> usize {
    find_configured_label(override_label, config)
        .and_then(|name| list.iter().position(|(label, _)| label.eq_ignore_ascii_case(&name)))
        .unwrap_or(0)
}

pub fn resolve_provider(
    config: &Settings,
    credential: Option<Credential>,
    mode_flag: Arc<AtomicU8>,
    override_label: Option<&str>,
) -> Result<ResolvedProvider, String> {
    let list = list_candidates(config, credential.is_some());
    if list.is_empty() {
        return Err(MISSING_PROVIDER_MESSAGE.to_string());
    }
    let index = pick_index(override_label, config, &list);
    let (label, candidate) = &list[index];
    let label = label.clone();
    match candidate {
        Candidate::Claude => {
            let credential = credential.ok_or("claude was selected, but its credential is missing")?;
            let provider = Arc::new(AnthropicProvider::new(credential, mode_flag));
            if let Some(model) = config.providers.get(CLAUDE_ID).and_then(|saved| saved.model.as_deref()) {
                provider.set_model(model);
            }
            Ok(ResolvedProvider { provider: provider.clone(), anthropic: Some(provider), label })
        }
        Candidate::Catalog(spec) => {
            let endpoint = resolve_endpoint(spec, config.providers.get(spec.id));
            validate_endpoint(spec, &endpoint, spec.id).map_err(|err| err.to_string())?;
            Ok(ResolvedProvider { provider: build_compatible_provider(spec, &endpoint), anthropic: None, label })
        }
        Candidate::Intern(intern) => {
            let (spec, endpoint) = resolve_intern_endpoint(intern).map_err(|err| err.to_string())?;
            Ok(ResolvedProvider { provider: build_compatible_provider(spec, &endpoint), anthropic: None, label })
        }
    }
}

pub fn find_model_presets(label: &str) -> Vec<String> {
    let config = stynx_core::config::load_config();
    let provider_id = config
        .interns
        .iter()
        .find(|intern| intern.name.eq_ignore_ascii_case(label))
        .map_or(label, |intern| intern.provider.as_str());
    stynx_providers::find_provider_spec(provider_id)
        .map(|spec| spec.models.iter().map(|model| model.to_string()).collect())
        .unwrap_or_default()
}
