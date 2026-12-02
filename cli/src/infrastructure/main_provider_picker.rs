use std::io::{self, Write};

use stynx_core::config::Settings;

pub fn resolve_choice(cli_override: Option<&str>, config: &Settings, labels: &[String]) -> Option<usize> {
    let configured = cli_override
        .map(str::to_string)
        .or_else(|| std::env::var("STYNX_MAIN_PROVIDER").ok())
        .or_else(|| config.main_provider.clone());
    let name = configured.as_deref().map(str::trim).filter(|name| !name.is_empty())?;
    labels.iter().position(|label| label.eq_ignore_ascii_case(name))
}

pub fn ask_choice(labels: &[String]) -> Option<usize> {
    if labels.len() < 2 {
        return Some(0);
    }
    println!("\n  Choose main agent provider:");
    for (position, label) in labels.iter().enumerate() {
        println!("    {}. {}", position + 1, label);
    }
    print!("\n  Enter number [1]: ");
    io::stdout().flush().ok();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return Some(0);
    }
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    trimmed.parse::<usize>().ok().filter(|number| (1..=labels.len()).contains(number)).map(|number| number - 1)
}
