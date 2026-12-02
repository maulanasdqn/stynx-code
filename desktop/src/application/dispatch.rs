use std::sync::Arc;

use stynx_agent::host::{AgentEvent, run_turn};
use stynx_core::Message;

use crate::application::session::Session;

pub fn dispatch<F>(session: Arc<Session>, message: Message, sink: F)
where
    F: Fn(AgentEvent) + Send + Sync + Clone + 'static,
{
    run_turn(&session.build_turn_context(), message, sink);
}
