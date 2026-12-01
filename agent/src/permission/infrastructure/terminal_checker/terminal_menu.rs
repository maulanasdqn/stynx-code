use std::io::Write;

use crossterm::{event, terminal};
use stynx_core::errors::{AppError, AppResult};

#[derive(Clone, Copy)]
pub(super) enum SelectResult {
    AllowOnce,
    AllowAlways,
    Deny,
}

pub(super) fn ask_in_terminal(title: &str, detail: &str, tool_name: &str, allow_scope: &str) -> AppResult<SelectResult> {
    let w = terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(80)
        .saturating_sub(4)
        .max(24);
    let inner = w;

    let detail_lines: Vec<String> = {
        let mut lines = Vec::new();
        let mut remaining = detail;
        while remaining.len() > inner {

            let break_at = remaining[..inner].rfind(' ').unwrap_or(inner);
            lines.push(remaining[..break_at].to_string());
            remaining = remaining[break_at..].trim_start();
        }
        if !remaining.is_empty() {
            lines.push(remaining.to_string());
        }
        if lines.is_empty() { lines.push(String::new()); }
        lines
    };
    let detail_line_count = detail_lines.len();

    let title_prefix = format!("─── {title} ");
    let title_fill = inner.saturating_sub(title_prefix.len());

    let _ = tool_name;
    let always_label = format!("Yes, and don't ask again for {allow_scope}");
    let options: Vec<(&str, SelectResult)> = vec![
        ("Yes", SelectResult::AllowOnce),
        (&always_label, SelectResult::AllowAlways),
        ("No", SelectResult::Deny),
    ];

    let mut selected = 0usize;
    let n = options.len();

    let mut out = std::io::stdout();

    let draw = |out: &mut dyn Write, sel: usize| -> std::io::Result<()> {

        write!(out, "\r\n  \x1b[33m\x1b[1m{title_prefix}{}\x1b[0m\r\n", "─".repeat(title_fill))?;

        for line in &detail_lines {
            write!(out, "  \x1b[2m{line}\x1b[0m\r\n")?;
        }

        write!(out, "  \x1b[2m{}\x1b[0m\r\n", "─".repeat(inner))?;

        write!(out, "\r\n")?;

        for (i, (label, _)) in options.iter().enumerate() {
            if i == sel {
                write!(out, "  \x1b[33m\x1b[1m❯\x1b[0m \x1b[1m{label}\x1b[0m\r\n")?;
            } else {
                write!(out, "    \x1b[2m{label}\x1b[0m\r\n")?;
            }
        }
        out.flush()
    };

    let total_lines = (4 + detail_line_count + n) as u16;

    let clear = |out: &mut dyn Write| -> std::io::Result<()> {
        write!(out, "\x1b[{total_lines}A\r\x1b[J")?;
        out.flush()
    };

    draw(&mut out, selected).ok();

    terminal::enable_raw_mode().map_err(|e| AppError::Tool(e.to_string()))?;

    let result = loop {
        if !event::poll(std::time::Duration::from_millis(50)).unwrap_or(false) {
            continue;
        }
        use event::{Event, KeyCode, KeyModifiers};
        if let Event::Key(k) = event::read().map_err(|e| AppError::Tool(e.to_string()))? { match (k.code, k.modifiers) {
            (KeyCode::Up, _) => {
                selected = selected.checked_sub(1).unwrap_or(n - 1);
                clear(&mut out).ok();
                draw(&mut out, selected).ok();
            }
            (KeyCode::Down, _) => {
                selected = (selected + 1) % n;
                clear(&mut out).ok();
                draw(&mut out, selected).ok();
            }
            (KeyCode::Enter, _) => break Ok(options[selected].1),
            (KeyCode::Char('y'), KeyModifiers::NONE) | (KeyCode::Char('Y'), KeyModifiers::NONE) => {
                break Ok(SelectResult::AllowOnce);
            }
            (KeyCode::Char('a'), KeyModifiers::NONE) | (KeyCode::Char('A'), KeyModifiers::NONE) => {
                break Ok(SelectResult::AllowAlways);
            }
            (KeyCode::Char('n'), KeyModifiers::NONE) | (KeyCode::Char('N'), KeyModifiers::NONE)
            | (KeyCode::Esc, _) => {
                break Ok(SelectResult::Deny);
            }
            (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                break Err(AppError::Interrupted);
            }
            _ => {}
        } }
    };

    terminal::disable_raw_mode().ok();
    clear(&mut out).ok();

    result
}
