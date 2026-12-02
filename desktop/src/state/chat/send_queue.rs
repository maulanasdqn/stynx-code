use gpui_kit::Context;

use crate::application::dispatch::dispatch;
use crate::application::session::build_user_message;
use crate::domain::models::ImagePayload;
use crate::runtime;
use crate::state::references;

use super::{Attachment, ChatEvent, ChatState, FeedItem, FeedKind};

#[derive(Clone, Debug, PartialEq)]
pub struct MessageContext {
    pub label: String,
    pub prompt: String,
}

#[derive(Clone)]
pub struct Queued {
    pub text: String,
    pub images: Vec<Attachment>,
    pub context: Option<MessageContext>,
}

impl ChatState {
    pub fn queue(&self) -> &[Queued] {
        &self.queue
    }

    pub fn send(
        &mut self,
        text: String,
        images: Vec<Attachment>,
        context: Option<MessageContext>,
        cx: &mut Context<Self>,
    ) {
        let text = text.trim().to_string();
        if text.is_empty() && images.is_empty() {
            return;
        }
        if self.streaming {
            self.queue.push(Queued { text, images, context });
            cx.notify();
            return;
        }
        self.dispatch(Queued { text, images, context }, cx);
    }

    fn dispatch(&mut self, message: Queued, cx: &mut Context<Self>) {
        if self.remote.is_some() {
            self.send_remote(message.text, cx);
            return;
        }
        self.dispatch_local(message, cx);
    }

    fn dispatch_local(&mut self, message: Queued, cx: &mut Context<Self>) {
        let Queued { text, images, context } = message;
        let Some(session) = self.app.read(cx).session() else {
            self.push_error("No engine session — open a workspace first.".into(), cx);
            return;
        };
        if !text.is_empty() {
            self.history.append(&text);
        }
        let (body, reference_count) = self.inject_references(&text);
        let payload = format_payload(context.as_ref(), body);
        let id = self.next_id();
        let payloads: Vec<ImagePayload> = images.iter().map(|image| image.payload.clone()).collect();
        self.feed.push(FeedItem {
            id,
            kind: FeedKind::User {
                text,
                images,
                reference_count,
                context: context.map(|context| context.label),
            },
        });
        let Some(message) = build_user_message(&payload, &payloads) else {
            return;
        };
        self.streaming = true;
        self.set_status("Thinking…", cx);
        let sink = self.app.read(cx).sink();
        let _guard = runtime::get_runtime().enter();
        dispatch(session, message, move |event| {
            sink(event);
        });
        cx.notify();
    }

    fn inject_references(&mut self, text: &str) -> (String, usize) {
        if self.references_dirty && !self.references.is_empty() {
            self.references_dirty = false;
            (references::inject(&self.references, text), self.references.len())
        } else {
            (text.to_string(), 0)
        }
    }

    pub fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.on_idle(cx);
        self.push_error(message, cx);
    }

    fn push_error(&mut self, message: String, cx: &mut Context<Self>) {
        let id = self.next_id();
        self.feed.push(FeedItem { id, kind: FeedKind::Assistant { text: format!("⚠️ {message}") } });
        cx.notify();
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        if self.stop_remote(cx) {
            return;
        }
        if let Some(session) = self.app.read(cx).session() {
            session.cancel();
        }
        self.on_idle(cx);
        cx.notify();
    }

    pub fn remove_queued_message(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.queue.len() {
            self.queue.remove(index);
            cx.notify();
        }
    }

    pub(super) fn drain_queue(&mut self, cx: &mut Context<Self>) {
        if self.queue.is_empty() || self.streaming {
            return;
        }
        let next = self.queue.remove(0);
        self.dispatch(next, cx);
    }

    pub fn select_previous_prompt(&mut self, current: &str) -> Option<String> {
        self.history.select_previous(current)
    }

    pub fn select_next_prompt(&mut self) -> Option<String> {
        self.history.select_next()
    }

    pub fn set_draft(&mut self, text: String, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::SetDraft(text));
    }

    pub fn append_draft(&mut self, text: String, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::AppendDraft(text));
    }

    pub fn focus_composer(&mut self, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::FocusComposer);
    }
}

fn format_payload(context: Option<&MessageContext>, body: String) -> String {
    match context {
        Some(context) => format!("{}\n\n{}", context.prompt, body),
        None => body,
    }
}
