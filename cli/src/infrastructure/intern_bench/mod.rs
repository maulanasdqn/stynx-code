mod judge;
mod report;
mod tasks;

use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::time::{Duration, Instant};

use stynx_core::config::HooksConfig;
use stynx_agent::engine::QueryEngine;
use stynx_core::{PermissionChecker, Provider};
use stynx_tools::ToolRegistry;

use super::agent_tool::InternTool;

use judge::judge;
use report::{format_markdown, format_summary};

pub use tasks::{BENCH_TASKS, BenchTask};

const PER_TASK_TIMEOUT: Duration = Duration::from_secs(180);
const PASS_THRESHOLD: u8 = 6;

struct TaskResult {
    task_id: &'static str,
    category: &'static str,
    score: u8,
    secs: f64,
    note: String,
}

struct InternReport {
    name: String,
    results: Vec<TaskResult>,
}

impl InternReport {
    fn total_score(&self) -> u32 {
        self.results.iter().map(|r| r.score as u32).sum()
    }
    fn max_score(&self) -> u32 {
        (self.results.len() as u32) * 10
    }
    fn avg_score(&self) -> f64 {
        if self.results.is_empty() {
            0.0
        } else {
            self.total_score() as f64 / self.results.len() as f64
        }
    }
    fn passed(&self) -> usize {
        self.results.iter().filter(|r| r.score >= PASS_THRESHOLD).count()
    }
    fn total_secs(&self) -> f64 {
        self.results.iter().map(|r| r.secs).sum()
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn run_intern_bench(
    interns: &[Arc<InternTool>],
    judge_provider: Arc<dyn Provider>,
    judge_permission: Arc<dyn PermissionChecker>,
    judge_mode: Arc<AtomicU8>,
    judge_hooks: HooksConfig,
    filter: Option<&str>,
) -> (String, String) {
    let selected = select_interns(interns, filter);

    if selected.is_empty() {
        let message = match filter {
            Some(f) => format!("no intern named '{f}'. run /intern-bench with no name to test all."),
            None => "no interns configured.".to_string(),
        };
        return (message.clone(), message);
    }

    let judge_engine = QueryEngine::new(
        judge_provider,
        Arc::new(ToolRegistry::new()),
        judge_permission,
        judge_mode,
        judge_hooks,
    )
    .with_max_turns(2);

    let mut reports: Vec<InternReport> = Vec::new();

    for intern in &selected {
        reports.push(run_intern_tasks(intern, &judge_engine).await);
    }

    reports.sort_by(|a, b| {
        b.avg_score()
            .partial_cmp(&a.avg_score())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.total_secs().partial_cmp(&b.total_secs()).unwrap_or(std::cmp::Ordering::Equal))
    });

    (format_summary(&reports), format_markdown(&reports))
}

fn select_interns<'a>(interns: &'a [Arc<InternTool>], filter: Option<&str>) -> Vec<&'a Arc<InternTool>> {
    interns
        .iter()
        .filter(|t| match filter {
            Some(f) => t.label().eq_ignore_ascii_case(f),
            None => true,
        })
        .collect()
}

async fn run_intern_tasks(intern: &InternTool, judge_engine: &QueryEngine) -> InternReport {
    let mut results: Vec<TaskResult> = Vec::new();
    for task in BENCH_TASKS {
        results.push(run_bench_task(intern, task, judge_engine).await);
    }
    InternReport {
        name: intern.label().to_string(),
        results,
    }
}

async fn run_bench_task(intern: &InternTool, task: &BenchTask, judge_engine: &QueryEngine) -> TaskResult {
    let started = Instant::now();
    let output = match tokio::time::timeout(PER_TASK_TIMEOUT, intern.run_task(task.prompt)).await {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => format!("[intern error] {e}"),
        Err(_) => "[timeout] intern did not finish in time".to_string(),
    };
    let secs = started.elapsed().as_secs_f64();
    let (score, note) = judge(judge_engine, task, &output).await;
    TaskResult {
        task_id: task.id,
        category: task.category,
        score,
        secs,
        note,
    }
}
