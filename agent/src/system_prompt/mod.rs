use crate::prompt_sections::{
    Environment, build_actions_section, build_caveman_section, build_tasks_section, build_efficiency_section,
    build_engineering_section, build_environment_section, build_intro_section, build_system_section, build_tone_section,
    build_tools_section,
};

mod environment;
mod intern_guidance;

pub use environment::build_environment;

use environment::{is_rust_project, load_claude_md};
use intern_guidance::{build_intercept_section, build_mentor_section, build_session_section};

fn format_today_date() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut days = secs / 86400;
    let mut year = 1970u32;
    loop {
        let in_year: u64 = if is_leap(year) { 366 } else { 365 };
        if days < in_year { break; }
        days -= in_year;
        year += 1;
    }
    let leap = is_leap(year);
    let months: [u64; 12] = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 1u32;
    for m in months {
        if days < m { break; }
        days -= m;
        month += 1;
    }
    format!("{year}-{month:02}-{:02}", days + 1)
}

fn is_leap(y: u32) -> bool {
    (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400)
}

pub fn build_system_prompt(
    env: &Environment,
    tool_names: &[String],
    skills: &[(String, String, Option<String>)],
    commit_attribution: bool,
) -> String {
    let today = format_today_date();

    let mut sections = vec![
        build_intro_section(),
        build_system_section(),
        build_tasks_section(),
        build_engineering_section(),
        build_actions_section(),
        build_tools_section(tool_names),
        build_tone_section(),
        build_efficiency_section(),
        build_caveman_section(),
    ];

    if is_rust_project(&env.cwd) {
        sections.push(build_rust_section());
    }

    sections.push(build_session_section());

    sections.push(build_intercept_section());

    sections.push(build_mentor_section());

    if !skills.is_empty() {
        sections.push(build_skills_section(skills));
    }

    sections.push(build_rules_section(commit_attribution));

    sections.push(build_environment_section(env));

    if let Some(ref gs) = env.git_status {
        sections.push(format!("gitStatus: {gs}"));
    }

    let claude_md = load_claude_md(&env.cwd);
    if !claude_md.is_empty() {
        sections.push(format!("# Project Instructions (CLAUDE.md)\n\n{claude_md}"));
    }

    sections.push(format!("# Current Date\nToday's date is {today}."));

    sections.join("\n\n")
}

fn build_skills_section(skills: &[(String, String, Option<String>)]) -> String {
    let mut skill_section = "# User-defined Skills\nThe following custom skills are available as slash commands:\n".to_string();
    for (name, desc, when_to_use) in skills {
        skill_section.push_str(&format!(" - /{name}: {desc}\n"));
        if let Some(wtu) = when_to_use {
            skill_section.push_str(&format!("   When to use: {wtu}\n"));
        }
    }
    skill_section.push_str("\nWhen a task matches a skill's purpose, suggest the user invoke it with the slash command.");
    skill_section
}

fn build_rules_section(commit_attribution: bool) -> String {
    let commit_line = if commit_attribution {
        "  - Commit attribution is allowed (Co-Authored-By trailers, etc.)."
    } else {
        "  - No AI/assistant attribution in commits (no Co-Authored-By, no \"Generated with\")."
    };
    format!(
        "# Project-specific rules\n \
 - No code comments of any kind.\n\
{commit_line}\n \
 - Max 200 lines per source file — split before reaching the limit.\n \
 - Single-responsibility files. Low coupling, high cohesion."
    )
}

fn build_rust_section() -> String {
    "# Rust Project Context
 - Use `cargo check` (not build) for fast feedback. `cargo clippy -- -D warnings` for lints. `cargo fmt` for formatting.
 - Respect the borrow checker. Prefer `?` over `unwrap`. Use `-p <crate>` for workspace targets.
 - Prefer iterators and combinators. Avoid blocking in async contexts.
 - Run `cargo check` after edits to confirm correctness.".to_string()
}
