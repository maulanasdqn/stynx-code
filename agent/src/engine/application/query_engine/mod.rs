use std::sync::{Arc, atomic::AtomicU8};

use stynx_core::config::HooksConfig;
use stynx_core::errors::{AppError, AppResult};
use stynx_core::{
    ContentBlock, Conversation, Message, PermissionChecker, PermissionLevel, PermissionMode,
    Provider, Role, StopReason,
};
use stynx_tools::ToolRegistry;

use crate::engine::application::undo::UndoStack;
use crate::engine::domain::EngineEvent;
use super::hook_runner::run_stop_hooks;

mod reply;
mod tool_calls;
mod tool_results;

struct AbortOnDrop<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl<T> AbortOnDrop<T> {
    async fn join(mut self) -> Result<T, tokio::task::JoinError> {
        (&mut self.0).await
    }
}

pub struct QueryEngine {
    provider: Arc<dyn Provider>,
    registry: Arc<ToolRegistry>,
    permission: Arc<dyn PermissionChecker>,
    hooks: HooksConfig,
    max_turns: usize,
    mode: Arc<AtomicU8>,
    undo_stack: Arc<UndoStack>,
}

impl QueryEngine {
    pub fn new(
        provider: Arc<dyn Provider>,
        registry: Arc<ToolRegistry>,
        permission: Arc<dyn PermissionChecker>,
        mode: Arc<AtomicU8>,
        hooks: HooksConfig,
    ) -> Self {
        Self {
            provider, registry, permission, hooks, mode,
            max_turns: 200,
            undo_stack: Arc::new(UndoStack::default()),
        }
    }

    pub fn with_max_turns(mut self, n: usize) -> Self {
        self.max_turns = n;
        self
    }

    pub fn mode_flag(&self) -> Arc<AtomicU8> { self.mode.clone() }
    pub fn undo_stack(&self) -> Arc<UndoStack> { self.undo_stack.clone() }

    pub async fn run<F>(
        &self,
        conversation: Conversation,
        on_event: F,
    ) -> AppResult<Conversation>
    where
        F: FnMut(EngineEvent) + Send,
    {
        let runner = TurnRunner { engine: self, on_event, last_input_tokens: 0 };
        runner.run_turns(conversation).await
    }

    fn build_tool_definitions(&self) -> Vec<serde_json::Value> {
        let is_plan = PermissionMode::load(&self.mode) == PermissionMode::Plan;
        if is_plan {
            self.registry.list_tool_definitions(|t| {
                t.permission_level() == PermissionLevel::ReadOnly || t.name() == "exit_plan_mode"
            })
        } else {
            self.registry.list_tool_definitions(|t| {
                t.name() != "enter_plan_mode" && t.name() != "exit_plan_mode"
            })
        }
    }
}

struct TurnRunner<'a, F> {
    engine: &'a QueryEngine,
    on_event: F,
    last_input_tokens: u64,
}

impl<F> TurnRunner<'_, F>
where
    F: FnMut(EngineEvent) + Send,
{
    async fn run_turns(mut self, mut conversation: Conversation) -> AppResult<Conversation> {
        for turn in 0..self.engine.max_turns {
            let (assistant_blocks, stop_reason) = self.start_turn(turn, &mut conversation).await?;

            if !matches!(stop_reason, StopReason::ToolUse) {
                self.close_turn().await;
                return Ok(conversation);
            }

            let (tool_results, exit_plan_called) = self.run_tool_calls(&assistant_blocks).await?;
            conversation.push(Message {
                role: Role::User,
                content: tool_results,
            });

            if exit_plan_called {
                (self.on_event)(EngineEvent::TurnComplete);
                return Ok(conversation);
            }
        }

        Err(AppError::MaxTurnsExceeded(self.engine.max_turns))
    }

    async fn start_turn(
        &mut self,
        turn: usize,
        conversation: &mut Conversation,
    ) -> AppResult<(Vec<ContentBlock>, StopReason)> {
        tracing::info!(turn, "starting provider turn");
        let tools = self.engine.build_tool_definitions();
        self.compact_if_large(conversation).await?;
        let (assistant_blocks, stop_reason) = self.fetch_reply(conversation, &tools).await?;
        conversation.push(Message::new_assistant(assistant_blocks.clone()));
        Ok((assistant_blocks, stop_reason))
    }

    async fn close_turn(&mut self) {
        (self.on_event)(EngineEvent::TurnComplete);
        let stop_out = run_stop_hooks(&self.engine.hooks).await;
        if !stop_out.is_empty() {
            (self.on_event)(EngineEvent::HookOutput { source: "stop".into(), output: stop_out });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AbortOnDrop;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[tokio::test]
    async fn test_abort_on_drop_cancels_a_running_task() {
        let completed = Arc::new(AtomicBool::new(false));
        let flag = completed.clone();
        let guard = AbortOnDrop(tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            flag.store(true, Ordering::SeqCst);
        }));

        drop(guard);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        assert!(
            !completed.load(Ordering::SeqCst),
            "dropped task must be aborted, not left running to completion",
        );
    }

    #[tokio::test]
    async fn test_join_yields_the_value_on_normal_completion() {
        let guard = AbortOnDrop(tokio::spawn(async { 42u8 }));
        assert_eq!(guard.join().await.unwrap(), 42);
    }
}
