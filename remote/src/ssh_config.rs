use std::collections::HashSet;
use std::path::{Path, PathBuf};

const MAX_INCLUDE_DEPTH: usize = 4;
const PATTERN_CHARS: [char; 3] = ['*', '?', '!'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshHost {
    pub alias: String,
    pub host_name: Option<String>,
    pub user: Option<String>,
}

impl SshHost {
    fn new(alias: &str) -> Self {
        Self { alias: alias.to_string(), host_name: None, user: None }
    }

    pub fn address(&self) -> String {
        let host_name = self.host_name.as_deref().unwrap_or(&self.alias);
        match &self.user {
            Some(user) => format!("{user}@{host_name}"),
            None => host_name.to_string(),
        }
    }
}

pub fn list_ssh_hosts() -> Vec<SshHost> {
    let Some(home) = stynx_core::config::resolve_home_dir() else { return Vec::new() };
    let ssh_dir = home.join(".ssh");
    let mut seen = HashSet::new();
    load_hosts_from(&ssh_dir.join("config"), &ssh_dir, 0)
        .into_iter()
        .filter(|host| seen.insert(host.alias.clone()))
        .collect()
}

fn load_hosts_from(path: &Path, ssh_dir: &Path, depth: usize) -> Vec<SshHost> {
    if depth > MAX_INCLUDE_DEPTH {
        return Vec::new();
    }
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut hosts = Vec::new();
    let mut block_start = 0;
    for (key, value) in text.lines().filter_map(split_directive) {
        match key.as_str() {
            "host" => {
                block_start = hosts.len();
                hosts.extend(value.split_whitespace().filter(|alias| is_plain_alias(alias)).map(SshHost::new));
            }
            "match" => block_start = hosts.len(),
            "include" => {
                for included in resolve_includes(value, ssh_dir) {
                    hosts.extend(load_hosts_from(&included, ssh_dir, depth + 1));
                }
                block_start = hosts.len();
            }
            _ => apply_host_option(&mut hosts[block_start..], &key, value),
        }
    }
    hosts
}

fn apply_host_option(block: &mut [SshHost], key: &str, value: &str) {
    for host in block {
        let field = match key {
            "hostname" => &mut host.host_name,
            "user" => &mut host.user,
            _ => return,
        };
        field.get_or_insert_with(|| value.to_string());
    }
}

fn split_directive(line: &str) -> Option<(String, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (key, value) = line.split_once(is_separator)?;
    let value = value.trim_start_matches(is_separator).trim().trim_matches('"');
    Some((key.to_ascii_lowercase(), value))
}

fn is_separator(character: char) -> bool {
    character.is_whitespace() || character == '='
}

fn is_plain_alias(alias: &str) -> bool {
    !alias.contains(PATTERN_CHARS)
}

fn resolve_includes(value: &str, ssh_dir: &Path) -> Vec<PathBuf> {
    value
        .split_whitespace()
        .map(|pattern| resolve_include_pattern(pattern, ssh_dir))
        .filter_map(|pattern| glob::glob(&pattern).ok())
        .flat_map(|paths| paths.filter_map(Result::ok))
        .collect()
}

fn resolve_include_pattern(pattern: &str, ssh_dir: &Path) -> String {
    if let Some(rest) = pattern.strip_prefix("~/") {
        let home = ssh_dir.parent().unwrap_or(ssh_dir);
        return home.join(rest).display().to_string();
    }
    if Path::new(pattern).is_absolute() {
        return pattern.to_string();
    }
    ssh_dir.join(pattern).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hosts_keep_their_options_and_skip_patterns() {
        let dir = std::env::temp_dir().join(format!("stynx-ssh-config-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("config.d")).expect("the test can create a temp folder");
        let config = "Host raspi pi\n  HostName 10.0.0.2\n  User ms\nHost *\n  User root\nInclude config.d/*\n";
        std::fs::write(dir.join("config"), config).expect("the test can write a config");
        std::fs::write(dir.join("config.d/work"), "Host=vps\n  User=deck\n").expect("the test can write an include");

        let hosts = load_hosts_from(&dir.join("config"), &dir, 0);
        let aliases: Vec<_> = hosts.iter().map(|host| host.alias.as_str()).collect();
        assert_eq!(aliases, ["raspi", "pi", "vps"]);
        assert_eq!(hosts[0].address(), "ms@10.0.0.2");
        assert_eq!(hosts[1].address(), "ms@10.0.0.2");
        assert_eq!(hosts[2].address(), "deck@vps");
        std::fs::remove_dir_all(&dir).ok();
    }
}
