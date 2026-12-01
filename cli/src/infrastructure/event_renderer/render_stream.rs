use std::io::{self, Write};

use stynx_core::EngineEvent;

use super::super::terminal::{BOLD, DIM, GREEN, RED, RESET, YELLOW};

pub fn render_stream_event(event: &EngineEvent, json_mode: bool) {
    if let EngineEvent::Error(msg) = event {
        eprintln!("  {RED}{BOLD}error:{RESET} {msg}");
        return;
    }
    if !json_mode {
        render_reply_event(event);
    }
}

fn render_reply_event(event: &EngineEvent) {
    match event {
        EngineEvent::TextDelta(text) => {
            print!("{text}");
            io::stdout().flush().ok();
        }
        EngineEvent::ToolStart { name, .. } => {
            eprint!("\n  {DIM}{YELLOW}⚡ {name}{RESET} ");
            io::stderr().flush().ok();
        }
        EngineEvent::ToolOutput { chunk, .. } => {
            eprint!("{DIM}{chunk}{RESET}");
            io::stderr().flush().ok();
        }
        EngineEvent::ToolResult { name, is_error, .. } => {
            let icon = if *is_error {
                format!("{RED}✗")
            } else {
                format!("{GREEN}✓")
            };
            eprintln!("{icon}{RESET} {DIM}{name}{RESET}");
        }
        EngineEvent::Usage { input_tokens, output_tokens } => {
            if *input_tokens > 0 || *output_tokens > 0 {
                eprintln!(
                    "  {DIM}tokens: {input_tokens} in / {output_tokens} out{RESET}"
                );
            }
        }
        EngineEvent::TurnComplete => {
            println!();
        }
        _ => render_notice_event(event),
    }
}

fn render_notice_event(event: &EngineEvent) {
    match event {
        EngineEvent::Compacted { original_turns } => {
            eprintln!("  {DIM}(compacted {original_turns} turns){RESET}");
        }
        EngineEvent::ModeChanged { mode } => {
            eprintln!("  {DIM}mode → {}{RESET}", mode.label());
        }
        EngineEvent::HookOutput { source, output } => {
            eprintln!("  {DIM}[{source}] {output}{RESET}");
        }
        EngineEvent::SubAgentProgress { label, summary } => {
            eprintln!("  {DIM}↪ {label}: {summary}{RESET}");
        }
        EngineEvent::SubAgentDone { label } => {
            eprintln!("  {DIM}↪ {label}: done{RESET}");
        }
        EngineEvent::RetryNotice { attempt, max_attempts, delay_ms, message } => {
            eprintln!(
                "  {YELLOW}⟳ provider busy ({message}) — retry {attempt}/{max_attempts} in {}s{RESET}",
                delay_ms / 1000
            );
        }
        _ => {}
    }
}
