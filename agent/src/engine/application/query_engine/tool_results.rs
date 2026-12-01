use stynx_core::errors::{AppError, AppResult};
use stynx_core::{ContentBlock, PermissionMode};

use crate::engine::application::hook_runner::{PreToolDecision, run_post_tool_use};
use crate::engine::domain::EngineEvent;
use super::TurnRunner;
use super::tool_calls::{ToolOutcome, ToolUse};

impl<F> TurnRunner<'_, F>
where
    F: FnMut(EngineEvent) + Send,
{
    pub(super) async fn build_tool_results(
        &mut self,
        tool_uses: &[ToolUse],
        outcomes: Vec<(PreToolDecision, ToolOutcome)>,
    ) -> AppResult<(Vec<ContentBlock>, bool)> {
        let mut tool_results = Vec::new();
        let mut exit_plan_called = false;
        for (tool_use, outcome) in tool_uses.iter().zip(outcomes) {
            let (block, is_plan_exit) = self.build_tool_result(tool_use, outcome).await?;
            tool_results.push(block);
            exit_plan_called |= is_plan_exit;
        }
        Ok((tool_results, exit_plan_called))
    }

    async fn build_tool_result(
        &mut self,
        tool_use: &ToolUse,
        outcome: (PreToolDecision, ToolOutcome),
    ) -> AppResult<(ContentBlock, bool)> {
        let (id, name, _) = tool_use;
        let (pre, exec_result) = outcome;
        if !pre.output.is_empty() {
            (self.on_event)(EngineEvent::HookOutput { source: "pre-tool".into(), output: pre.output });
        }
        if pre.blocked {
            (self.on_event)(EngineEvent::ToolResult { name: name.clone(), output: pre.reason.clone(), is_error: true });
            let block = ContentBlock::ToolResult { tool_use_id: id.clone(), content: pre.reason, is_error: Some(true) };
            return Ok((block, false));
        }
        let result: AppResult<String> = match exec_result {
            Ok(r) => r,
            Err(e) => Err(AppError::Tool(e.to_string())),
        };
        match result {
            Ok(output) => Ok(self.accept_tool_output(tool_use, output).await),
            Err(ref e) if e.is_interrupted() => Err(AppError::Interrupted),
            Err(e) => {
                let message = e.to_string();
                (self.on_event)(EngineEvent::ToolResult { name: name.clone(), output: message.clone(), is_error: true });
                let block = ContentBlock::ToolResult { tool_use_id: id.clone(), content: message, is_error: Some(true) };
                Ok((block, false))
            }
        }
    }

    async fn accept_tool_output(&mut self, tool_use: &ToolUse, output: String) -> (ContentBlock, bool) {
        let (id, name, input) = tool_use;
        let input_json = input.to_string();
        let post = run_post_tool_use(&self.engine.hooks, name, &input_json, &output).await;
        if !post.is_empty() {
            (self.on_event)(EngineEvent::HookOutput { source: "post-tool".into(), output: post });
        }
        (self.on_event)(EngineEvent::ToolResult { name: name.clone(), output: output.clone(), is_error: false });
        let block = ContentBlock::ToolResult { tool_use_id: id.clone(), content: output, is_error: None };
        let is_plan_exit = name == "exit_plan_mode";
        if is_plan_exit {
            PermissionMode::Normal.apply_to(&self.engine.mode);
            (self.on_event)(EngineEvent::ModeChanged { mode: PermissionMode::Normal });
        }
        (block, is_plan_exit)
    }
}
