use std::sync::Arc;
use std::sync::atomic::AtomicU8;

use stynx_core::{Conversation, Provider};
use crate::tui::TuiApp;

use crate::infrastructure::command_handler::run_slash_command;
use crate::infrastructure::skills::Skill;
use crate::infrastructure::command_types::CommandAction;

pub(super) async fn run_tui_slash_command(
    cmd: &str,
    provider: &Arc<dyn Provider>,
    anthropic: Option<&stynx_providers::AnthropicProvider>,
    config: &stynx_core::config::Settings,
    mode_flag: &Arc<AtomicU8>,
    system_prompt: &str,
    cwd: &str,
    conversation: &Conversation,
    skills: &[Skill],
    pinned_files: &mut Vec<String>,
    tui: &mut TuiApp,
) -> Option<CommandAction> {
    use crate::infrastructure::app_actions::{copy_last_response, add_pinned_file, show_files, show_skills};
    use crate::infrastructure::app_help::show_help;

    match cmd {
        "/quit" | "/exit" => return Some(CommandAction::Quit),
        "/version" => {
            tui.state.push_system_message(format!("stynx-code v{}", env!("CARGO_PKG_VERSION")));
            return None;
        }
        "/files" => { show_files(pinned_files); return None; }
        "/copy" => { copy_last_response(conversation); return None; }
        "/help" => { show_until_enter(tui, || show_help(skills)); return None; }
        "/skills" => { show_until_enter(tui, || show_skills(skills)); return None; }
        _ => {}
    }
    if let Some(path) = cmd.strip_prefix("/add ") {
        add_pinned_file(path, pinned_files);
        return None;
    }

    tui.leave_alt();
    let result = run_slash_command(
        cmd, &**provider, anthropic, config, mode_flag,
        system_prompt, cwd, conversation, skills,
    ).await;
    tui.enter_alt();
    result
}

fn show_until_enter(tui: &mut TuiApp, show: impl FnOnce()) {
    tui.leave_alt();
    show();
    let _ = std::io::stdin().read_line(&mut String::new());
    tui.enter_alt();
}
