use crate::application::interns::InternEntry;
use crate::domain::models::InternInfo;

/// One intern as shown: its live status merged with its settings.json
/// entry, when it has one.
pub struct InternRow {
    pub name: String,
    pub provider: String,
    pub model: String,
    pub description: String,
    pub key_env: String,
    pub available: bool,
    pub config: Option<InternEntry>,
}

impl InternRow {
    pub fn state(&self) -> String {
        if self.available {
            "ready".into()
        } else if self.key_env.is_empty() {
            "not configured".into()
        } else {
            format!("needs {}", self.key_env)
        }
    }

    /// The form's starting entry and the name it replaces on save.
    pub fn draft(&self) -> (InternEntry, Option<String>) {
        match &self.config {
            Some(config) => (config.clone(), Some(config.name.clone())),
            None => (
                InternEntry {
                    name: self.name.clone(),
                    provider: self.provider.clone(),
                    model: self.model.clone(),
                    description: Some(self.description.clone()).filter(|text| !text.is_empty()),
                    base_url: None,
                    api_key_env: Some(self.key_env.clone()).filter(|text| !text.is_empty()),
                },
                None,
            ),
        }
    }
}

pub fn rows(status: &[InternInfo], configs: &[InternEntry]) -> Vec<InternRow> {
    let live = status.iter().map(|info| InternRow {
        name: info.name.clone(),
        provider: info.provider.clone(),
        model: info.model.clone(),
        description: info.description.clone(),
        key_env: info.key_env.clone(),
        available: info.available,
        config: configs.iter().find(|config| config.name == info.name).cloned(),
    });
    let unlisted = configs.iter().filter(|config| !status.iter().any(|info| info.name == config.name)).map(|config| {
        InternRow {
            name: config.name.clone(),
            provider: config.provider.clone(),
            model: config.model.clone(),
            description: config.description.clone().unwrap_or_default(),
            key_env: config.api_key_env.clone().unwrap_or_default(),
            available: false,
            config: Some(config.clone()),
        }
    });
    live.chain(unlisted).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(name: &str, available: bool) -> InternInfo {
        InternInfo {
            name: name.into(),
            provider: "deepseek".into(),
            model: "deepseek-v4-flash".into(),
            description: "fast".into(),
            key_env: "DEEPSEEK_API_KEY".into(),
            available,
        }
    }

    fn config(name: &str) -> InternEntry {
        InternEntry { name: name.into(), provider: "openai".into(), model: "gpt".into(), ..Default::default() }
    }

    #[test]
    fn rows_merge_status_with_settings() {
        let merged = rows(&[info("netra", true), info("legacy", false)], &[config("netra"), config("draft")]);
        let names: Vec<_> = merged.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["netra", "legacy", "draft"]);
        assert_eq!(merged[0].config.as_ref().map(|c| c.provider.as_str()), Some("openai"));
        assert!(merged[1].config.is_none());
        assert!(!merged[2].available);
        assert_eq!(merged[0].state(), "ready");
        assert_eq!(merged[1].state(), "needs DEEPSEEK_API_KEY");
        assert_eq!(merged[2].state(), "not configured");
    }

    #[test]
    fn drafts_edit_the_saved_entry_or_adopt_a_listed_one() {
        let saved = rows(&[], &[config("draft")]).remove(0).draft();
        assert_eq!(saved, (config("draft"), Some("draft".to_string())));
        let (adopted, previous) = rows(&[info("legacy", false)], &[]).remove(0).draft();
        assert_eq!(previous, None);
        assert_eq!(adopted.api_key_env.as_deref(), Some("DEEPSEEK_API_KEY"));
        assert_eq!(adopted.description.as_deref(), Some("fast"));
    }
}
