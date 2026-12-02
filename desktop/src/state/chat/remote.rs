use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::Context;
use stynx_agent::host::AgentEvent;
use stynx_agent::permission::PromptChoice;
use stynx_remote::{AgentRequest, MachineLink, PermissionAnswer, RemoteError};

use super::{
    ChatEvent, ChatState, FeedItem, FeedKind, FileChange, PermissionPrompt, QuestionPrompt, Queued, StreamKind,
};
use crate::runtime;

#[derive(Clone)]
pub struct RemoteAgent {
    pub machine: String,
    pub agent_id: Option<String>,
    pub workspace: String,
    pub link: Arc<MachineLink>,
}

#[derive(Default)]
pub(super) struct LocalStash {
    feed: Vec<FeedItem>,
    tokens: (u64, u64),
    changes: Vec<FileChange>,
    is_streaming: bool,
    permission: Option<PermissionPrompt>,
    question: Option<QuestionPrompt>,
    queue: Vec<Queued>,
    stream_kind: Option<StreamKind>,
    current_tool_id: String,
    tool_inputs: HashMap<String, String>,
    backlog: Vec<AgentEvent>,
}

impl ChatState {
    pub fn remote(&self) -> Option<&RemoteAgent> {
        self.remote.as_ref()
    }

    pub fn open_remote(
        &mut self,
        agent: RemoteAgent,
        history: Vec<AgentEvent>,
        cx: &mut Context<Self>,
    ) {
        if self.stash.is_none() {
            self.stash = Some(self.take_local());
        }
        self.reset(cx);
        self.streaming = false;
        self.remote = Some(agent);
        for event in history {
            self.apply_remote_event(event, cx);
        }
        cx.notify();
    }

    pub fn close_remote(&mut self, cx: &mut Context<Self>) {
        self.remote = None;
        let Some(stash) = self.stash.take() else { return };
        self.reset(cx);
        let backlog = self.restore_local(stash);
        for event in backlog {
            self.apply_event(event, cx);
        }
        cx.notify();
    }

    pub(super) fn apply_local_event(&mut self, event: AgentEvent, cx: &mut Context<Self>) {
        match self.stash.as_mut() {
            Some(stash) => stash.backlog.push(event),
            None => self.apply_event(event, cx),
        }
    }

    pub(super) fn discard_local(&mut self, cx: &mut Context<Self>) {
        match self.stash.as_mut() {
            Some(stash) => *stash = LocalStash::default(),
            None => self.reset(cx),
        }
    }

    fn take_local(&mut self) -> LocalStash {
        LocalStash {
            feed: std::mem::take(&mut self.feed),
            tokens: self.tokens,
            changes: std::mem::take(&mut self.changes),
            is_streaming: self.streaming,
            permission: self.permission.take(),
            question: self.question.take(),
            queue: std::mem::take(&mut self.queue),
            stream_kind: self.stream_kind.take(),
            current_tool_id: std::mem::take(&mut self.current_tool_id),
            tool_inputs: std::mem::take(&mut self.tool_inputs),
            backlog: Vec::new(),
        }
    }

    fn restore_local(&mut self, stash: LocalStash) -> Vec<AgentEvent> {
        self.feed = stash.feed;
        self.tokens = stash.tokens;
        self.changes = stash.changes;
        self.streaming = stash.is_streaming;
        self.permission = stash.permission;
        self.question = stash.question;
        self.queue = stash.queue;
        self.stream_kind = stash.stream_kind;
        self.current_tool_id = stash.current_tool_id;
        self.tool_inputs = stash.tool_inputs;
        stash.backlog
    }

    pub fn apply_remote_event(&mut self, event: AgentEvent, cx: &mut Context<Self>) {
        let AgentEvent::UserPrompt { text } = event else {
            self.apply_event(event, cx);
            return;
        };
        let id = self.next_id();
        let kind = FeedKind::User { text, images: Vec::new(), reference_count: 0, context: None };
        self.feed.push(FeedItem { id, kind });
        self.stream_kind = None;
        self.streaming = true;
    }

    pub(super) fn send_remote(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(agent) = self.remote.clone() else { return };
        self.streaming = true;
        match agent.agent_id {
            Some(agent_id) => {
                self.run_remote(cx, async move { agent.link.send_prompt(agent_id, text).await });
            }
            None => self.start_remote_agent(agent, text, cx),
        }
        cx.notify();
    }

    fn start_remote_agent(&mut self, agent: RemoteAgent, text: String, cx: &mut Context<Self>) {
        self.apply_remote_event(AgentEvent::UserPrompt { text: text.clone() }, cx);
        let RemoteAgent { machine, workspace, link, .. } = agent;
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                let summary = link.start_agent(workspace, None).await.map_err(|err| err.to_string())?;
                link.send_prompt(summary.id.clone(), text).await.map_err(|err| err.to_string())?;
                Ok(summary)
            })
            .await;
            this.update(cx, |chat, cx| match result {
                Ok(agent) => cx.emit(ChatEvent::RemoteAgentStarted { machine, agent }),
                Err(message) => chat.show_error(message, cx),
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn stop_remote(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(agent) = self.remote.clone() else { return false };
        let Some(agent_id) = agent.agent_id else { return true };
        self.run_remote(cx, async move { agent.link.stop_turn(agent_id).await });
        true
    }

    pub(super) fn answer_remote_permission(
        &mut self,
        prompt: (u64, PromptChoice),
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(agent) = self.remote.clone() else { return false };
        let Some(agent_id) = agent.agent_id else { return true };
        let (request_id, choice) = prompt;
        let answer = PermissionAnswer::from_prompt_choice(choice);
        let request = AgentRequest { agent_id, request_id };
        self.run_remote(cx, async move { agent.link.answer_permission(request, answer).await });
        true
    }

    pub(super) fn answer_remote_question(
        &mut self,
        prompt: (u64, Option<String>),
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(agent) = self.remote.clone() else { return false };
        let Some(agent_id) = agent.agent_id else { return true };
        let (request_id, answer) = prompt;
        let request = AgentRequest { agent_id, request_id };
        self.run_remote(cx, async move { agent.link.answer_question(request, answer).await });
        true
    }

    fn run_remote(
        &self,
        cx: &mut Context<Self>,
        request: impl Future<Output = Result<(), RemoteError>> + Send + 'static,
    ) {
        cx.spawn(async move |this, cx| {
            let result =
                runtime::run(async move { request.await.map_err(|err| err.to_string()) }).await;
            if let Err(message) = result {
                this.update(cx, |chat, cx| chat.show_error(message, cx)).ok();
            }
        })
        .detach();
    }
}
