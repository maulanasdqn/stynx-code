use std::io::{self, Write};

use crossterm::event::{self, Event, KeyCode, KeyEvent};
use crossterm::terminal;

use super::{BOLD, CYAN, DIM, GREEN, RESET};

pub fn select_from_list(
    title: &str,
    items: &[(String, String)],
    current: &str,
) -> Option<String> {
    if items.is_empty() {
        return None;
    }

    let selected_index: usize = items
        .iter()
        .position(|(v, _)| v == current)
        .unwrap_or(0);

    terminal::enable_raw_mode().ok()?;

    let total_lines = items.len() + 4;
    for _ in 0..total_lines {
        println!();
    }
    print!("\x1b[{}A", total_lines);
    io::stdout().flush().ok();

    let list = ChoiceList { title, items, current, total_lines };
    list.render(selected_index);

    let result = read_list_choice(&list, selected_index);

    print!("\r\x1b[2K");
    for _ in 1..total_lines {
        print!("\x1b[B\r\x1b[2K");
    }

    print!("\x1b[{}A", total_lines - 1);
    io::stdout().flush().ok();

    terminal::disable_raw_mode().ok();

    result
}

struct ChoiceList<'a> {
    title: &'a str,
    items: &'a [(String, String)],
    current: &'a str,
    total_lines: usize,
}

impl ChoiceList<'_> {
    fn render(&self, selected: usize) {
        render_list(self.title, self.items, selected, self.current, self.total_lines);
    }

    fn find_digit_choice(&self, key: char) -> Option<String> {
        let digit = key.to_digit(10)?;
        let n = digit as usize;
        if n >= 1 && n <= self.items.len() {
            return Some(self.items[n - 1].0.clone());
        }
        None
    }
}

fn read_list_choice(list: &ChoiceList, mut selected_index: usize) -> Option<String> {
    let items = list.items;
    loop {
        if !event::poll(std::time::Duration::from_millis(100)).unwrap_or(false) {
            continue;
        }
        match event::read() {
            Ok(Event::Key(KeyEvent { code: KeyCode::Up, .. })) => {
                selected_index = if selected_index == 0 { items.len() - 1 } else { selected_index - 1 };
                list.render(selected_index);
            }
            Ok(Event::Key(KeyEvent { code: KeyCode::Down, .. })) => {
                selected_index = (selected_index + 1) % items.len();
                list.render(selected_index);
            }
            Ok(Event::Key(KeyEvent { code: KeyCode::Enter, .. })) => {
                return Some(items[selected_index].0.clone());
            }
            Ok(Event::Key(KeyEvent { code: KeyCode::Esc, .. })) => {
                return None;
            }
            Ok(Event::Key(KeyEvent { code: KeyCode::Char(c), .. })) => {
                if let Some(choice) = list.find_digit_choice(c) {
                    return Some(choice);
                }
            }
            _ => {}
        }
    }
}

fn render_list(
    title: &str,
    items: &[(String, String)],
    selected: usize,
    current: &str,
    total_lines: usize,
) {

    print!("\r\x1b[2K");

    print!("\x1b[B\r\x1b[2K  {BOLD}{title}{RESET}");

    print!("\x1b[B\r\x1b[2K");

    for (i, (value, label)) in items.iter().enumerate() {
        print!("\x1b[B\r\x1b[2K");
        let is_current = value == current;
        let tag = if is_current {
            format!(" {GREEN}(current){RESET}")
        } else {
            String::new()
        };

        if i == selected {
            print!("  {CYAN}{BOLD}\u{276f}{RESET} {BOLD}{label}{RESET}{tag}");
        } else {
            print!("    {DIM}{label}{RESET}{tag}");
        }
    }

    print!("\x1b[B\r\x1b[2K  {DIM}\u{2191}/\u{2193} navigate  Enter select  Esc cancel{RESET}");

    print!("\x1b[{}A", total_lines - 1);

    io::stdout().flush().ok();
}
