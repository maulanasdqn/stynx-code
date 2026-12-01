use std::collections::HashMap;

use crate::domain::ide_git::GitStatus;
use crate::state::ide::extract_parent;
use crate::ui::theme::Palette;

pub(super) fn compute_git_badges(status: &GitStatus) -> HashMap<String, char> {
    fn get_priority(badge: char) -> u8 {
        match badge {
            'U' => 4,
            'D' => 3,
            'M' | 'A' | 'R' => 2,
            '?' => 1,
            _ => 0,
        }
    }
    let prefix = if status.prefix.is_empty() { String::new() } else { format!("{}/", status.prefix) };
    let mut badges: HashMap<String, char> = HashMap::new();
    for entry in status.conflicted.iter().chain(&status.staged).chain(&status.unstaged) {
        let Some(path) = entry.path.strip_prefix(prefix.as_str()) else { continue };
        let badge = entry.status.chars().next().unwrap_or('M');
        let current = badges.get(path).copied();
        if current.is_none_or(|current| get_priority(badge) > get_priority(current)) {
            badges.insert(path.to_string(), badge);
        }
        let mut dir = extract_parent(path);
        while !dir.is_empty() {
            badges.entry(dir.to_string()).or_insert('•');
            dir = extract_parent(dir);
        }
    }
    badges
}

pub(super) fn get_badge_color(badge: char, palette: Palette) -> gpui_kit::Hsla {
    match badge {
        '?' | 'A' => palette.green,
        'D' | 'U' => palette.red,
        '•' => palette.secondary,
        _ => palette.orange,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ide_git::GitEntry;

    #[test]
    fn test_badges_mark_files_and_parent_folders() {
        let status = GitStatus {
            is_repo: true,
            prefix: "app".into(),
            unstaged: vec![
                GitEntry { path: "app/src/main.rs".into(), orig_path: None, status: "M".into() },
                GitEntry { path: "other/x.rs".into(), orig_path: None, status: "M".into() },
            ],
            conflicted: vec![GitEntry { path: "app/src/main.rs".into(), orig_path: None, status: "U".into() }],
            ..GitStatus::default()
        };
        let badges = compute_git_badges(&status);
        assert_eq!(badges.get("src/main.rs"), Some(&'U'));
        assert_eq!(badges.get("src"), Some(&'•'));
        assert!(!badges.contains_key("other/x.rs"));
    }
}
