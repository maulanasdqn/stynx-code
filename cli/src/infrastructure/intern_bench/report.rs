use super::{BENCH_TASKS, InternReport, PASS_THRESHOLD};

fn get_medal(rank: usize) -> &'static str {
    match rank {
        0 => "🥇",
        1 => "🥈",
        2 => "🥉",
        _ => "  ",
    }
}

pub(super) fn format_summary(reports: &[InternReport]) -> String {
    let mut out = String::new();
    let name_w = reports.iter().map(|r| r.name.len()).max().unwrap_or(8).max(8);

    out.push_str(&format!(
        "🏁 Intern Benchmark — {} intern(s) × {} tasks\n\n",
        reports.len(),
        BENCH_TASKS.len()
    ));

    out.push_str("Leaderboard (avg score, then speed):\n");
    for (i, r) in reports.iter().enumerate() {
        out.push_str(&format!(
            "  {medal} #{rank}  {name:<name_w$}  {avg:>4.1}/10   pass {pass}/{total}   {secs:>6.1}s\n",
            medal = get_medal(i),
            rank = i + 1,
            name = r.name,
            avg = r.avg_score(),
            pass = r.passed(),
            total = r.results.len(),
            secs = r.total_secs(),
        ));
    }

    out.push('\n');
    out.push_str(&format!("Per-task scores (/10):\n  {:<22}", "task"));
    for r in reports {
        out.push_str(&format!("{:>10}", r.name));
    }
    out.push('\n');
    for (ti, task) in BENCH_TASKS.iter().enumerate() {
        out.push_str(&format!("  {:<22}", format!("{} ({})", task.id, task.category)));
        for r in reports {
            let s = r.results.get(ti).map(|x| x.score).unwrap_or(0);
            out.push_str(&format!("{s:>10}"));
        }
        out.push('\n');
    }

    out.push_str("\nfull report → .stynx/intern-bench.md\n");
    out
}

pub(super) fn format_markdown(reports: &[InternReport]) -> String {
    let mut md = String::new();
    md.push_str("# Intern Benchmark Report\n\n");
    md.push_str(&format!(
        "{} intern(s) graded across {} tasks by the main model (LLM-as-judge), 0–10 scale, pass ≥ {PASS_THRESHOLD}.\n\n",
        reports.len(),
        BENCH_TASKS.len()
    ));

    push_markdown_leaderboard(&mut md, reports);
    push_markdown_scores(&mut md, reports);
    push_judge_notes(&mut md, reports);

    md
}

fn push_markdown_leaderboard(md: &mut String, reports: &[InternReport]) {
    md.push_str("## Leaderboard\n\n");
    md.push_str("| Rank | Intern | Avg /10 | Total | Passed | Time |\n");
    md.push_str("|------|--------|---------|-------|--------|------|\n");
    for (i, r) in reports.iter().enumerate() {
        md.push_str(&format!(
            "| {} | {} | {:.1} | {}/{} | {}/{} | {:.1}s |\n",
            i + 1,
            r.name,
            r.avg_score(),
            r.total_score(),
            r.max_score(),
            r.passed(),
            r.results.len(),
            r.total_secs(),
        ));
    }
}

fn push_markdown_scores(md: &mut String, reports: &[InternReport]) {
    md.push_str("\n## Per-task scores\n\n");
    md.push_str("| Task | Category |");
    for r in reports {
        md.push_str(&format!(" {} |", r.name));
    }
    md.push('\n');
    md.push_str("|------|----------|");
    for _ in reports {
        md.push_str("------|");
    }
    md.push('\n');
    for (ti, task) in BENCH_TASKS.iter().enumerate() {
        md.push_str(&format!("| {} | {} |", task.id, task.category));
        for r in reports {
            let s = r.results.get(ti).map(|x| x.score).unwrap_or(0);
            md.push_str(&format!(" {s} |"));
        }
        md.push('\n');
    }
}

fn push_judge_notes(md: &mut String, reports: &[InternReport]) {
    md.push_str("\n## Judge notes\n\n");
    for r in reports {
        md.push_str(&format!("### {}\n\n", r.name));
        for res in &r.results {
            md.push_str(&format!(
                "- **{}** ({}) — {}/10, {:.1}s — {}\n",
                res.task_id, res.category, res.score, res.secs, res.note
            ));
        }
        md.push('\n');
    }
}
