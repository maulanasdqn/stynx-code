use std::collections::HashMap;

use serde_json::Value;
use stynx_core::errors::AppResult;
use stynx_core::ContentBlock;
use tokio::task::JoinError;

use crate::engine::application::hook_runner::{PreToolDecision, run_pre_tool_use};
use crate::engine::application::tool_executor::run_tool;
use crate::engine::domain::EngineEvent;
use super::{AbortOnDrop, QueryEngine, TurnRunner};

pub(super) type ToolUse = (String, String, Value);
pub(super) type ToolOutcome = Result<AppResult<String>, JoinError>;

impl<F> TurnRunner<'_, F>
where
    F: FnMut(EngineEvent) + Send,
{
    pub(super) async fn run_tool_calls(
        &mut self,
        assistant_blocks: &[ContentBlock],
    ) -> AppResult<(Vec<ContentBlock>, bool)> {
        let tool_uses = list_tool_uses(assistant_blocks);

        let mut pre_outs = Vec::new();
        for (_, name, input) in &tool_uses {
            let pre = run_pre_tool_use(&self.engine.hooks, name, &input.to_string()).await;
            pre_outs.push(pre);
        }

        let exec_results = self.run_tools(&tool_uses, &pre_outs).await;
        let outcomes = pre_outs.into_iter().zip(exec_results).collect();
        self.build_tool_results(&tool_uses, outcomes).await
    }

    async fn run_tools(
        &mut self,
        tool_uses: &[ToolUse],
        pre_outs: &[PreToolDecision],
    ) -> Vec<ToolOutcome> {
        let mut result_map = self.engine.run_parallel_tools(tool_uses, pre_outs).await;
        let mut exec_results: Vec<ToolOutcome> = Vec::with_capacity(tool_uses.len());
        for (index, ((_, name, input), pre)) in tool_uses.iter().zip(pre_outs.iter()).enumerate() {
            if pre.blocked {
                exec_results.push(Ok(Ok(String::new())));
            } else if let Some(result) = result_map.remove(&index) {
                exec_results.push(result);
            } else {
                exec_results.push(Ok(self.run_streamed_tool(name, input).await));
            }
        }
        exec_results
    }

    async fn run_streamed_tool(&mut self, name: &str, input: &Value) -> AppResult<String> {
        let engine = self.engine;
        let (otx, mut orx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let exec = stynx_core::domain::tool_stream::TOOL_STREAM.scope(
            otx,
            run_tool(&engine.registry, &engine.permission, name, input, &engine.undo_stack),
        );
        tokio::pin!(exec);
        loop {
            tokio::select! {
                biased;
                Some(chunk) = orx.recv() => {
                    (self.on_event)(EngineEvent::ToolOutput { name: name.to_string(), chunk });
                }
                result = &mut exec => {
                    while let Ok(chunk) = orx.try_recv() {
                        (self.on_event)(EngineEvent::ToolOutput { name: name.to_string(), chunk });
                    }
                    break result;
                }
            }
        }
    }
}

impl QueryEngine {
    async fn run_parallel_tools(
        &self,
        tool_uses: &[ToolUse],
        pre_outs: &[PreToolDecision],
    ) -> HashMap<usize, ToolOutcome> {
        let mut parallel_handles: Vec<(usize, AbortOnDrop<AppResult<String>>)> = Vec::new();
        for (index, ((_, name, input), pre)) in tool_uses.iter().zip(pre_outs.iter()).enumerate() {
            if pre.blocked {
                continue;
            }
            let tool = self.registry.get(name);
            let is_safe = tool.is_some_and(|t| t.is_concurrent_safe(input));
            if is_safe {
                parallel_handles.push((index, self.start_tool(name, input)));
            }
        }

        let parallel_results: Vec<_> = futures::future::join_all(
            parallel_handles
                .into_iter()
                .map(|(index, handle)| async move { (index, handle.join().await) }),
        )
        .await;
        parallel_results.into_iter().collect()
    }

    fn start_tool(&self, name: &str, input: &Value) -> AbortOnDrop<AppResult<String>> {
        let reg = self.registry.clone();
        let perm = self.permission.clone();
        let ud = self.undo_stack.clone();
        let tool_name = name.to_string();
        let tool_input = input.clone();
        AbortOnDrop(tokio::spawn(async move {
            run_tool(&reg, &perm, &tool_name, &tool_input, &ud).await
        }))
    }
}

fn list_tool_uses(assistant_blocks: &[ContentBlock]) -> Vec<ToolUse> {
    assistant_blocks
        .iter()
        .filter_map(|b| match b {
            ContentBlock::ToolUse { id, name, input } => Some((id.clone(), name.clone(), input.clone())),
            _ => None,
        })
        .collect()
}
