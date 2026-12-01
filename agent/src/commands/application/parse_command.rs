use crate::commands::domain::SlashCommand;

pub fn parse_command(input: &str) -> Option<SlashCommand> {
    let trimmed = input.trim();
    parse_exact_command(trimmed).or_else(|| parse_command_with_argument(trimmed))
}

fn parse_exact_command(trimmed: &str) -> Option<SlashCommand> {
    match trimmed {
        "/help" => Some(SlashCommand::Help),
        "/clear" => Some(SlashCommand::Clear),
        "/compact" => Some(SlashCommand::Compact),
        "/cost" => Some(SlashCommand::Cost),
        "/quit" | "/exit" => Some(SlashCommand::Quit),
        "/diff" => Some(SlashCommand::Diff),
        "/status" => Some(SlashCommand::Status),
        "/doctor" => Some(SlashCommand::Doctor),
        "/config" => Some(SlashCommand::Config),
        "/permissions" => Some(SlashCommand::Permissions),
        "/plan" => Some(SlashCommand::Plan),
        "/usage" => Some(SlashCommand::Usage),
        "/mode" => Some(SlashCommand::Mode),
        "/model" => Some(SlashCommand::Model(String::new())),
        "/session" => Some(SlashCommand::Session(String::new())),
        "/think" => Some(SlashCommand::Think),
        "/files" => Some(SlashCommand::Files),
        "/memory" => Some(SlashCommand::Memory),
        "/export" => Some(SlashCommand::Export),
        "/review" => Some(SlashCommand::Review),
        "/commit" => Some(SlashCommand::Commit),
        "/fast" => Some(SlashCommand::Fast),
        "/effort" => Some(SlashCommand::Effort(String::new())),
        "/copy" => Some(SlashCommand::Copy),
        "/login" => Some(SlashCommand::Login),
        "/logout" => Some(SlashCommand::Logout),
        "/vim" => Some(SlashCommand::Vim),
        "/version" => Some(SlashCommand::Version),
        "/rewind" => Some(SlashCommand::Rewind(1)),
        _ => None,
    }
}

fn parse_command_with_argument(trimmed: &str) -> Option<SlashCommand> {
    if let Some(rest) = trimmed.strip_prefix("/model ") {
        let name = rest.trim();
        if !name.is_empty() {
            return Some(SlashCommand::Model(name.to_string()));
        }
    }

    if let Some(rest) = trimmed.strip_prefix("/session ") {
        let id = rest.trim();
        if !id.is_empty() {
            return Some(SlashCommand::Session(id.to_string()));
        }
    }

    if let Some(rest) = trimmed.strip_prefix("/add ") {
        let path = rest.trim();
        if !path.is_empty() {
            return Some(SlashCommand::Add(path.to_string()));
        }
    }

    if let Some(rest) = trimmed.strip_prefix("/rewind ") {
        let n: usize = rest.trim().parse().unwrap_or(1);
        return Some(SlashCommand::Rewind(n.max(1)));
    }

    if let Some(rest) = trimmed.strip_prefix("/effort ") {
        let level = rest.trim().to_lowercase();
        if !level.is_empty() {
            return Some(SlashCommand::Effort(level));
        }
    }

    None
}
