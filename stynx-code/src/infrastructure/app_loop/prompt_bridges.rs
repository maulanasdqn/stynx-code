use stynx_code_permission::{PromptChoice, PromptRequest};
use stynx_code_tools::QuestionRequest;
use stynx_code_tui::PermissionChoice;

use super::AppLoop;

impl AppLoop {
    pub(super) fn read_bridge_requests(&mut self) {
        if self.pending_prompt.is_none() {
            if let Ok(req) = self.prompt_rx.try_recv() {
                let PromptRequest { tool_name, description, responder } = req;
                self.tui.state.modal.open_permission(tool_name, description);
                self.pending_prompt = Some(responder);
            }
        }

        if self.pending_question.is_some() && self.tui.state.modal.active.is_none() {
            if let Some(responder) = self.pending_question.take() {
                let _ = responder.send(None);
            }
        }

        if self.pending_question.is_none() && self.tui.state.modal.active.is_none() {
            if let Ok(req) = self.question_rx.try_recv() {
                let QuestionRequest { question, responder } = req;
                self.tui.state.modal.open_ask(question);
                self.pending_question = Some(responder);
            }
        }
    }

    pub(super) fn send_permission_decision(&mut self, choice: PermissionChoice) {
        if let Some(responder) = self.pending_prompt.take() {
            let mapped = match choice {
                PermissionChoice::Once => PromptChoice::AllowOnce,
                PermissionChoice::Always => PromptChoice::AllowAlways,
                PermissionChoice::Reject => PromptChoice::Deny,
            };
            let _ = responder.send(mapped);
        }
    }

    pub(super) fn send_question_answer(&mut self, value: String) {
        if let Some(responder) = self.pending_question.take() {
            let _ = responder.send(Some(value));
        }
    }
}
