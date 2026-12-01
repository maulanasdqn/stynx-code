use crate::truncus::client::ApiClient;
use crate::truncus::config::Config;
use crate::truncus::dto::ContextBundle;
use crate::truncus::project::extract_project_name;
use crate::truncus::util::format_date;

pub async fn recall_section(cwd: &str) -> Option<String> {
    let config = Config::load()?;
    let project = extract_project_name(cwd);
    let bundle = match ApiClient::new(&config).fetch_context(&project).await {
        Ok(bundle) => bundle,
        Err(e) => {
            tracing::debug!("truncus recall skipped: {e}");
            return None;
        }
    };
    if bundle.project_sessions.is_empty()
        && bundle.other_sessions.is_empty()
        && bundle.lessons.is_empty()
        && bundle.note_count == 0
    {
        return None;
    }
    Some(render(&project, &bundle))
}

fn render(project: &str, bundle: &ContextBundle) -> String {
    let mut text =
        String::from("Truncus memory — distilled summaries of your past sessions on this machine:\n");

    append_project_sessions(&mut text, project, bundle);
    append_other_sessions(&mut text, bundle);
    append_lessons(&mut text, project, bundle);

    if bundle.note_count > 0 {
        text.push_str(&format!(
            "\n## Knowledge base\nThis project has a knowledge base of {} notes. Use the `knowledge_search` tool to pull relevant notes on demand instead of loading everything.\n",
            bundle.note_count
        ));
    }

    text.push_str(
        "\n## Grounding — say \"I don't know\" when unsure\nAnswer from this memory, the loaded lessons, the knowledge base (knowledge_search), and the actual code. If none support a specific claim — a file, API, name, number, or past decision — say so plainly instead of inventing specifics.\n",
    );
    text.push_str(
        "\nUse the memory tools (memory_search, recent_sessions, get_session, lessons, knowledge_search) for deeper recall.\n",
    );
    text
}

fn append_project_sessions(text: &mut String, project: &str, bundle: &ContextBundle) {
    if bundle.project_sessions.is_empty() {
        return;
    }
    text.push_str(&format!("\n## Recent sessions in {project}\n"));
    for brief in &bundle.project_sessions {
        text.push_str(&format!(
            "\n### {} (session {})\n{}\n",
            format_date(brief.ended_at),
            brief.id,
            brief.summary
        ));
    }
}

fn append_other_sessions(text: &mut String, bundle: &ContextBundle) {
    if bundle.other_sessions.is_empty() {
        return;
    }
    text.push_str("\n## Recent sessions in other projects\n");
    for brief in &bundle.other_sessions {
        text.push_str(&format!(
            "\n### {} — {} (session {})\n{}\n",
            format_date(brief.ended_at),
            brief.project,
            brief.id,
            brief.summary
        ));
    }
}

fn append_lessons(text: &mut String, project: &str, bundle: &ContextBundle) {
    if bundle.lessons.is_empty() {
        return;
    }
    text.push_str(&format!("\n## Lessons learned in {project} — apply these\n"));
    for lesson in &bundle.lessons {
        text.push_str(&format!(
            "\n- **[{}] {}** — {}\n",
            lesson.category, lesson.title, lesson.insight
        ));
    }
}
