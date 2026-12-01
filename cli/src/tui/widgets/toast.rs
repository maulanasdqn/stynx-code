use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Widget},
};

use crate::tui::state::{ToastKind, ToastState};
use crate::tui::theme;

const NOTICE_ICON: &str = "\u{24D8}";
const SUCCESS_ICON: &str = "\u{2713}";
const WARNING_ICON: &str = "\u{25B3}";
const ERROR_ICON: &str = "\u{2717}";
const CARD_CHROME_COLUMNS: usize = 6;
const CARD_PADDING_ROWS: u16 = 2;
const CARD_GAP_ROWS: u16 = 1;

struct ToastLine {
    text: String,
    is_title: bool,
}

pub struct ToastStack<'a> {
    pub state: &'a ToastState,
}

impl<'a> ToastStack<'a> {
    pub fn new(state: &'a ToastState) -> Self {
        Self { state }
    }
}

impl<'a> Widget for ToastStack<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.state.items.is_empty() {
            return;
        }

        let max_box_w = 48u16.min(area.width.saturating_sub(2));
        if max_box_w < 14 {
            return;
        }
        let bg = theme::get_background_element();
        let right_edge = area.x + area.width.saturating_sub(1);
        let mut y = area.y + 1;

        for toast in &self.state.items {
            let (icon, color) = match toast.kind {
                ToastKind::Notice => (NOTICE_ICON, theme::get_accent()),
                ToastKind::Success => (SUCCESS_ICON, theme::get_success()),
                ToastKind::Warning => (WARNING_ICON, theme::get_warning()),
                ToastKind::Error => (ERROR_ICON, theme::get_error()),
            };

            let (title, body) = match toast.message.split_once('\n') {
                Some((t, b)) => (t.trim(), b.trim()),
                None => (toast.message.as_str(), ""),
            };

            let text_w = (max_box_w as usize).saturating_sub(CARD_CHROME_COLUMNS).max(1);
            let mut wrapped: Vec<ToastLine> = Vec::new();
            for text in wrap_plain(title, text_w) {
                wrapped.push(ToastLine { text, is_title: true });
            }
            if !body.is_empty() {
                for text in wrap_plain(body, text_w) {
                    wrapped.push(ToastLine { text, is_title: false });
                }
            }

            let longest = wrapped.iter().map(|line| line.text.chars().count()).max().unwrap_or(0);
            let box_w = (longest + CARD_CHROME_COLUMNS) as u16;
            let box_h = wrapped.len() as u16 + CARD_PADDING_ROWS;

            if y + box_h > area.y + area.height {
                break;
            }

            let x = right_edge.saturating_sub(box_w);
            let fill = Style::default().bg(bg);
            let bar = Span::styled("\u{258C}".to_string(), Style::default().fg(color).bg(bg));

            for row_i in 0..box_h {
                let row = Rect { x, y: y + row_i, width: box_w, height: 1 };
                Clear.render(row, buf);
                let mut spans = vec![bar.clone(), Span::styled(" ".to_string(), fill)];
                let content = row_i.checked_sub(1).and_then(|i| wrapped.get(i as usize));
                if let Some(line) = content {
                    let gutter = if row_i == 1 {
                        Span::styled(format!("{icon} "), Style::default().fg(color).bg(bg).add_modifier(Modifier::BOLD))
                    } else {
                        Span::styled("  ".to_string(), fill)
                    };
                    let text_style = if line.is_title {
                        Style::default().fg(theme::get_text()).bg(bg).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(theme::get_subtle()).bg(bg)
                    };
                    spans.push(gutter);
                    spans.push(Span::styled(line.text.clone(), text_style));
                }
                Paragraph::new(Line::from(spans)).style(fill).render(row, buf);
            }

            y += box_h + CARD_GAP_ROWS;
        }
    }
}

pub(crate) fn wrap_plain(s: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut current_line = String::new();

    for word in s.split_whitespace() {
        if current_line.is_empty() {
            if word.chars().count() > width {
                let mut chars: Vec<char> = word.chars().collect();
                while chars.len() > width {
                    lines.push(chars[..width].iter().collect());
                    chars.drain(..width);
                }
                current_line = chars.into_iter().collect();
            } else {
                current_line = word.to_string();
            }
        } else if current_line.chars().count() + 1 + word.chars().count() <= width {
            current_line.push(' ');
            current_line.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current_line));
            current_line = word.to_string();
        }
    }
    if !current_line.is_empty() || lines.is_empty() {
        lines.push(current_line);
    }
    lines
}
