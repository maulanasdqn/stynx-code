use crate::application::env_path::detect_login_path;
use crate::application::lsp::catalog::{SERVERS, install_dir, resolve};
use crate::domain::ide_lsp::ServerListing;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Status<'a> {
    Managed,
    Found(&'a str),
    Installable,
    Manual(&'a str),
}

pub(super) fn compute_status(server: &ServerListing) -> Status<'_> {
    match &server.location {
        Some(_) if server.managed => Status::Managed,
        Some(path) => Status::Found(path),
        None if server.installable => Status::Installable,
        None => Status::Manual(&server.hint),
    }
}

pub(super) fn is_filter_match(server: &ServerListing, needle: &str) -> bool {
    needle.is_empty()
        || server.name.to_lowercase().contains(needle)
        || server.extensions.iter().any(|ext| ext.contains(needle))
}

pub(super) fn detect_servers() -> Vec<ServerListing> {
    let path_var = detect_login_path();
    let managed_root = install_dir();
    SERVERS
        .iter()
        .map(|spec| {
            let location = resolve(spec, path_var).map(|(path, _)| path);
            let managed = matches!((&location, &managed_root), (Some(path), Some(root)) if path.starts_with(root));
            ServerListing {
                id: spec.id.into(),
                name: spec.name.into(),
                extensions: spec.extensions.iter().map(|ext| ext.to_string()).collect(),
                location: location.map(|path| path.to_string_lossy().to_string()),
                managed,
                installable: !spec.npm.is_empty(),
                hint: spec.hint.into(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_listing(location: Option<&str>, managed: bool, installable: bool) -> ServerListing {
        ServerListing {
            id: "typescript".into(),
            name: "TypeScript".into(),
            extensions: vec!["ts".into(), "tsx".into()],
            location: location.map(str::to_string),
            managed,
            installable,
            hint: "rustup component add rust-analyzer".into(),
        }
    }

    #[test]
    fn test_status_reflects_location_and_ownership() {
        assert_eq!(compute_status(&build_listing(Some("/home/u/.stynx/lsp/node_modules/.bin/vtsls"), true, true)), Status::Managed);
        assert_eq!(compute_status(&build_listing(Some("/usr/local/bin/vtsls"), false, true)), Status::Found("/usr/local/bin/vtsls"));
        assert_eq!(compute_status(&build_listing(None, false, true)), Status::Installable);
        assert_eq!(compute_status(&build_listing(None, false, false)), Status::Manual("rustup component add rust-analyzer"));
    }

    #[test]
    fn test_filter_matches_name_or_extension() {
        let ts = build_listing(None, false, true);
        assert!(is_filter_match(&ts, ""));
        assert!(is_filter_match(&ts, "type"));
        assert!(is_filter_match(&ts, "tsx"));
        assert!(!is_filter_match(&ts, "rust"));
    }
}
