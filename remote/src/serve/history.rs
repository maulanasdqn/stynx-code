use stynx_agent::host::AgentEvent;

use crate::protocol::AgentState;

pub(super) fn find_next_state(event: &AgentEvent) -> Option<AgentState> {
    match event {
        AgentEvent::Idle => Some(AgentState::Idle),
        AgentEvent::PermissionRequest { .. }
        | AgentEvent::AskUserRequest { .. }
        | AgentEvent::WorkspaceMessageRequest { .. } => Some(AgentState::Waiting),
        AgentEvent::Error { .. } | AgentEvent::Usage { .. } => None,
        _ => Some(AgentState::Working),
    }
}

pub(super) fn append_history(history: &mut Vec<AgentEvent>, event: AgentEvent) {
    let merged = match (history.last_mut(), &event) {
        (Some(AgentEvent::TextDelta { text }), AgentEvent::TextDelta { text: next })
        | (Some(AgentEvent::ThinkingDelta { text }), AgentEvent::ThinkingDelta { text: next }) => {
            text.push_str(next);
            true
        }
        (Some(AgentEvent::ToolInput { json_chunk }), AgentEvent::ToolInput { json_chunk: next }) => {
            json_chunk.push_str(next);
            true
        }
        (Some(AgentEvent::ToolOutput { name, chunk }), AgentEvent::ToolOutput { name: next_name, chunk: next })
            if name == next_name =>
        {
            chunk.push_str(next);
            true
        }
        _ => false,
    };
    if !merged {
        history.push(event);
    }
}

pub(super) fn remove_request(history: &mut Vec<AgentEvent>, request_id: u64) {
    history.retain(|event| match event {
        AgentEvent::PermissionRequest { id, .. }
        | AgentEvent::AskUserRequest { id, .. }
        | AgentEvent::WorkspaceMessageRequest { id, .. } => *id != request_id,
        _ => true,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_history_merges_deltas_and_drops_answered_requests() {
        let mut history = Vec::new();
        append_history(&mut history, AgentEvent::TextDelta { text: "Hel".into() });
        append_history(&mut history, AgentEvent::TextDelta { text: "lo".into() });
        append_history(&mut history, AgentEvent::PermissionRequest { id: 7, tool_name: "bash".into(), description: "ls".into() });
        assert_eq!(history.len(), 2);
        assert_eq!(history[0], AgentEvent::TextDelta { text: "Hello".into() });
        assert_eq!(find_next_state(&history[1]), Some(AgentState::Waiting));
        remove_request(&mut history, 7);
        assert_eq!(history.len(), 1);
    }
}
