use std::io::Write;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::{event, terminal};
use stynx_core::errors::{AppError, AppResult};

#[derive(Clone, Copy)]
pub(super) enum SelectResult {
    AllowOnce,
    AllowAlways,
    Deny,
}

const INITIAL_SELECTION: usize = 0;

struct TerminalMenu<'a> {
    title_prefix: String,
    width: usize,
    detail_lines: Vec<String>,
    options: Vec<(&'a str, SelectResult)>,
}

pub(super) fn ask_in_terminal(title: &str, detail: &str, tool_name: &str, allow_scope: &str) -> AppResult<SelectResult> {
    let w = terminal::size()
        .map(|(w, _)| w as usize)
        .unwrap_or(80)
        .saturating_sub(4)
        .max(24);
    let inner = w;

    let detail_lines = wrap_detail(detail, inner);

    let _ = tool_name;
    let always_label = format!("Yes, and don't ask again for {allow_scope}");
    let menu = TerminalMenu {
        title_prefix: format!("─── {title} "),
        width: inner,
        detail_lines,
        options: vec![
            ("Yes", SelectResult::AllowOnce),
            (&always_label, SelectResult::AllowAlways),
            ("No", SelectResult::Deny),
        ],
    };

    let mut out = std::io::stdout();

    menu.write_menu(&mut out, INITIAL_SELECTION).ok();

    terminal::enable_raw_mode().map_err(|e| AppError::Tool(e.to_string()))?;

    let result = run_menu_loop(&menu, &mut out);

    terminal::disable_raw_mode().ok();
    menu.clear(&mut out).ok();

    result
}

fn wrap_detail(detail: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut remaining = detail;
    while remaining.len() > width {

        let break_at = remaining[..width].rfind(' ').unwrap_or(width);
        lines.push(remaining[..break_at].to_string());
        remaining = remaining[break_at..].trim_start();
    }
    if !remaining.is_empty() {
        lines.push(remaining.to_string());
    }
    if lines.is_empty() { lines.push(String::new()); }
    lines
}

impl TerminalMenu<'_> {
    fn write_menu(&self, out: &mut dyn Write, selected: usize) -> std::io::Result<()> {
        let title_prefix = &self.title_prefix;
        let title_fill = self.width.saturating_sub(title_prefix.len());

        write!(out, "\r\n  \x1b[33m\x1b[1m{title_prefix}{}\x1b[0m\r\n", "─".repeat(title_fill))?;

        for line in &self.detail_lines {
            write!(out, "  \x1b[2m{line}\x1b[0m\r\n")?;
        }

        write!(out, "  \x1b[2m{}\x1b[0m\r\n", "─".repeat(self.width))?;

        write!(out, "\r\n")?;

        self.write_options(out, selected)?;
        out.flush()
    }

    fn write_options(&self, out: &mut dyn Write, selected: usize) -> std::io::Result<()> {
        for (option_index, (label, _)) in self.options.iter().enumerate() {
            if option_index == selected {
                write!(out, "  \x1b[33m\x1b[1m❯\x1b[0m \x1b[1m{label}\x1b[0m\r\n")?;
            } else {
                write!(out, "    \x1b[2m{label}\x1b[0m\r\n")?;
            }
        }
        Ok(())
    }

    fn clear(&self, out: &mut dyn Write) -> std::io::Result<()> {
        let total_lines = (4 + self.detail_lines.len() + self.options.len()) as u16;
        write!(out, "\x1b[{total_lines}A\r\x1b[J")?;
        out.flush()
    }

    fn update_menu(&self, out: &mut dyn Write, selected: usize) {
        self.clear(out).ok();
        self.write_menu(out, selected).ok();
    }
}

fn run_menu_loop(menu: &TerminalMenu, out: &mut dyn Write) -> AppResult<SelectResult> {
    let mut selected = INITIAL_SELECTION;
    let option_count = menu.options.len();
    loop {
        let Some(key) = read_menu_key()? else {
            continue;
        };
        match key.code {
            KeyCode::Up => {
                selected = selected.checked_sub(1).unwrap_or(option_count - 1);
                menu.update_menu(out, selected);
            }
            KeyCode::Down => {
                selected = (selected + 1) % option_count;
                menu.update_menu(out, selected);
            }
            KeyCode::Enter => return Ok(menu.options[selected].1),
            _ => {}
        }
        if let Some(result) = match_shortcut(key) {
            return result;
        }
    }
}

fn read_menu_key() -> AppResult<Option<KeyEvent>> {
    if !event::poll(std::time::Duration::from_millis(50)).unwrap_or(false) {
        return Ok(None);
    }
    match event::read().map_err(|e| AppError::Tool(e.to_string()))? {
        Event::Key(key) => Ok(Some(key)),
        _ => Ok(None),
    }
}

fn match_shortcut(key: KeyEvent) -> Option<AppResult<SelectResult>> {
    match (key.code, key.modifiers) {
        (KeyCode::Char('y'), KeyModifiers::NONE) | (KeyCode::Char('Y'), KeyModifiers::NONE) => {
            Some(Ok(SelectResult::AllowOnce))
        }
        (KeyCode::Char('a'), KeyModifiers::NONE) | (KeyCode::Char('A'), KeyModifiers::NONE) => {
            Some(Ok(SelectResult::AllowAlways))
        }
        (KeyCode::Char('n'), KeyModifiers::NONE) | (KeyCode::Char('N'), KeyModifiers::NONE)
        | (KeyCode::Esc, _) => {
            Some(Ok(SelectResult::Deny))
        }
        (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
            Some(Err(AppError::Interrupted))
        }
        _ => None,
    }
}
