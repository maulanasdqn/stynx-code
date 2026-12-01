use std::time::{SystemTime, UNIX_EPOCH};

use crate::tui::state::{AppState, DialogOption, SelectKind};
use crate::tui::state::app_state::SessionSummary;

fn format_age(seconds_ago: u64) -> String {
    match seconds_ago {
        0..=59 => "just now".into(),
        60..=3599 => format!("{}m ago", seconds_ago / 60),
        3600..=86_399 => format!("{}h ago", seconds_ago / 3600),
        _ => format!("{}d ago", seconds_ago / 86_400),
    }
}

struct SessionGroup<'a> {
    category: &'a str,
    now: u64,
}

fn push_session_options(entries: &mut Vec<DialogOption>, mut sessions: Vec<&SessionSummary>, group: SessionGroup) {
    sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    for s in sessions {
        let opt = DialogOption::new(&s.id, &s.title)
            .with_category(group.category)
            .with_footer(format_age(group.now.saturating_sub(s.updated_at)));
        entries.push(opt);
    }
}

pub fn open_session_list(state: &mut AppState) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut entries: Vec<DialogOption> = Vec::new();

    let pinned: Vec<_> = state
        .sidebar
        .sessions
        .iter()
        .filter(|s| s.pinned)
        .collect();
    push_session_options(&mut entries, pinned, SessionGroup { category: "Pinned", now });

    let today: Vec<_> = state
        .sidebar
        .sessions
        .iter()
        .filter(|s| !s.pinned)
        .collect();
    push_session_options(&mut entries, today, SessionGroup { category: "Recent", now });

    if entries.is_empty() {
        entries.push(
            DialogOption::new("__empty__", "No sessions yet")
                .with_description("Start a conversation to populate this list."),
        );
    }

    let current = if state.sidebar.session_id.is_empty() {
        None
    } else {
        Some(state.sidebar.session_id.clone())
    };

    state.modal.open_select(
        SelectKind::SessionList,
        "Sessions",
        entries,
        current,
        Some("^D delete  ^R rename".to_string()),
    );
}
