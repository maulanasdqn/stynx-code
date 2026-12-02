use std::sync::{Arc, Mutex as StdMutex};

use stynx_agent::host::{AgentEvent, EventSink, Responders, TurnContext, cancel_turn, install_bridges, run_turn};
use stynx_agent::{AppHandles, AppOptions};
use stynx_core::{Conversation, Message, Role};
use tokio::io::BufReader;
use tokio::sync::{Mutex, mpsc};

use crate::protocol::{AgentCommand, HostOutput, read_frame, write_frame};

const MAX_TOKENS: u32 = 16000;
const THINKING_BUDGET: u32 = 8000;

pub struct HostOptions {
    pub workspace: String,
    pub provider: Option<String>,
}

struct AgentHost {
    context: TurnContext,
    responders: Responders,
    sink: EventSink,
}

pub async fn run_agent_host(options: HostOptions) {
    stynx_agent::apply_persisted_keys();
    let (outputs, writer) = start_output_writer();
    let mut app_options = AppOptions::new(options.workspace.clone());
    app_options.provider_override = options.provider;
    match stynx_agent::build_app(app_options).await {
        Ok(handles) => {
            let host = build_host(handles, options.workspace, &outputs);
            host.read_commands().await;
        }
        Err(message) => {
            let _ = outputs.send(HostOutput::Failed { message });
        }
    }
    drop(outputs);
    let _ = writer.await;
}

fn start_output_writer() -> (mpsc::UnboundedSender<HostOutput>, tokio::task::JoinHandle<()>) {
    let (sender, mut receiver) = mpsc::unbounded_channel::<HostOutput>();
    let writer = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(output) = receiver.recv().await {
            if write_frame(&mut stdout, &output).await.is_err() {
                break;
            }
        }
    });
    (sender, writer)
}

fn build_host(handles: AppHandles, workspace: String, outputs: &mpsc::UnboundedSender<HostOutput>) -> AgentHost {
    let event_outputs = outputs.clone();
    let sink: EventSink = Arc::new(move |event| {
        let is_routable = !matches!(event, AgentEvent::WorkspaceMessageRequest { .. });
        is_routable && event_outputs.send(HostOutput::Event { event }).is_ok()
    });
    let responders = install_bridges(&handles, sink.clone());
    if let Some(provider) = &handles.anthropic {
        provider.set_max_tokens(MAX_TOKENS);
        provider.set_thinking_budget(THINKING_BUDGET);
    }
    let conversation = Conversation { system: Some(handles.system_prompt.clone()), messages: Vec::new() };
    let context = TurnContext {
        engine: handles.engine,
        conversation: Arc::new(Mutex::new(conversation)),
        session_repo: handles.session_repo,
        current_session_id: Arc::new(StdMutex::new(None)),
        workspace_path: workspace,
        current_task: Arc::new(StdMutex::new(None)),
    };
    let _ = outputs.send(HostOutput::Ready { provider: handles.provider_label, model: handles.model_id });
    AgentHost { context, responders, sink }
}

impl AgentHost {
    async fn read_commands(&self) {
        let mut stdin = BufReader::new(tokio::io::stdin());
        while let Ok(Some(command)) = read_frame::<AgentCommand>(&mut stdin).await {
            self.run_command(command);
        }
        cancel_turn(&self.context);
    }

    fn run_command(&self, command: AgentCommand) {
        match command {
            AgentCommand::Prompt { text } => self.start_turn(&text),
            AgentCommand::Stop => {
                cancel_turn(&self.context);
                (self.sink)(AgentEvent::Idle);
            }
            AgentCommand::AnswerPermission { request_id, answer } => {
                self.responders.answer_permission(request_id, answer.to_prompt_choice());
            }
            AgentCommand::AnswerQuestion { request_id, answer } => self.responders.answer_question(request_id, answer),
        }
    }

    fn start_turn(&self, text: &str) {
        let content = stynx_agent::commands::expand_message_content(text);
        if content.is_empty() {
            return;
        }
        let sink = self.sink.clone();
        let message = Message { role: Role::User, content };
        run_turn(&self.context, message, move |event| {
            sink(event);
        });
    }
}
