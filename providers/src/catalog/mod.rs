mod hosts;
mod labs;

pub const CLAUDE_ID: &str = "claude";
pub const CUSTOM_ID: &str = "custom";

const ANTHROPIC_ALIAS: &str = "anthropic";
const STANDARD_OUTPUT_TOKENS: u32 = 4096;
const LARGE_OUTPUT_TOKENS: u32 = 16384;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Anthropic,
    OpenAiCompatible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProviderKind {
    Lab,
    Host,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPolicy {
    Required,
    Optional,
    Unused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthHeader {
    Bearer,
    ApiKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenLimitField {
    MaxTokens,
    MaxCompletionTokens,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dialect {
    pub auth_header: AuthHeader,
    pub token_limit_field: TokenLimitField,
    pub has_usage_option: bool,
    pub max_output_tokens: u32,
}

impl Dialect {
    pub const STANDARD: Self = Self {
        auth_header: AuthHeader::Bearer,
        token_limit_field: TokenLimitField::MaxTokens,
        has_usage_option: true,
        max_output_tokens: STANDARD_OUTPUT_TOKENS,
    };
    pub const LARGE_OUTPUT: Self = Self { max_output_tokens: LARGE_OUTPUT_TOKENS, ..Self::STANDARD };
    pub const OPENAI: Self = Self {
        token_limit_field: TokenLimitField::MaxCompletionTokens,
        ..Self::LARGE_OUTPUT
    };
    pub const AZURE: Self = Self { auth_header: AuthHeader::ApiKey, ..Self::OPENAI };
    pub const STRICT: Self = Self { has_usage_option: false, ..Self::STANDARD };
}

#[derive(Debug, Clone, Copy)]
pub struct ProviderSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub summary: &'static str,
    pub kind: ProviderKind,
    pub protocol: Protocol,
    pub base_url: &'static str,
    pub base_url_hint: &'static str,
    pub key_env: &'static str,
    pub key_policy: KeyPolicy,
    pub key_url: &'static str,
    pub models: &'static [&'static str],
    pub dialect: Dialect,
}

impl ProviderSpec {
    pub fn default_model(&self) -> &'static str {
        self.models.first().copied().unwrap_or_default()
    }

    pub fn needs_base_url(&self) -> bool {
        self.base_url.is_empty()
    }

    pub fn is_native(&self) -> bool {
        self.protocol == Protocol::Anthropic
    }

    pub fn base_url_env(&self) -> String {
        format!("{}_BASE_URL", self.id.to_ascii_uppercase())
    }

    pub fn model_env(&self) -> String {
        format!("{}_MODEL", self.id.to_ascii_uppercase())
    }
}

pub fn list_provider_specs() -> impl Iterator<Item = &'static ProviderSpec> {
    labs::LABS.iter().chain(hosts::HOSTS).chain(hosts::LOCAL)
}

pub fn find_provider_spec(id: &str) -> Option<&'static ProviderSpec> {
    let wanted = id.trim();
    let wanted = if wanted.eq_ignore_ascii_case(ANTHROPIC_ALIAS) { CLAUDE_ID } else { wanted };
    list_provider_specs().find(|spec| spec.id.eq_ignore_ascii_case(wanted))
}

pub fn find_dialect(id: &str) -> Dialect {
    find_provider_spec(id).map_or(Dialect::STANDARD, |spec| spec.dialect)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn test_ids_are_unique_and_lowercase() {
        let mut seen = HashSet::new();
        for spec in list_provider_specs() {
            assert!(seen.insert(spec.id), "duplicate provider id {}", spec.id);
            assert_eq!(spec.id, spec.id.to_ascii_lowercase());
        }
    }

    #[test]
    fn test_each_spec_is_usable() {
        for spec in list_provider_specs() {
            let has_key_env = !spec.key_env.is_empty();
            assert_eq!(has_key_env, spec.key_policy != KeyPolicy::Unused, "{}", spec.id);
            assert!(spec.needs_base_url() != spec.base_url_hint.is_empty(), "{}", spec.id);
            assert!(spec.id == CUSTOM_ID || !spec.models.is_empty(), "{}", spec.id);
        }
    }

    #[test]
    fn test_find_accepts_case_and_alias() {
        assert_eq!(find_provider_spec("Anthropic").map(|spec| spec.id), Some(CLAUDE_ID));
        assert_eq!(find_provider_spec(" OpenRouter ").map(|spec| spec.id), Some("openrouter"));
        assert!(find_provider_spec("nope").is_none());
        assert_eq!(find_dialect("openai").token_limit_field, TokenLimitField::MaxCompletionTokens);
        assert_eq!(find_dialect("nope"), Dialect::STANDARD);
    }
}
