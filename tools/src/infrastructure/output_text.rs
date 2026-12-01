use std::process::Output;

const MAX_OUTPUT_LEN: usize = 100_000;

pub(super) fn format_command_output(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    let mut result = String::new();
    if !stdout.is_empty() {
        result.push_str(&stdout);
    }
    if !stderr.is_empty() {
        if !result.is_empty() {
            result.push('\n');
        }
        result.push_str("STDERR:\n");
        result.push_str(&stderr);
    }
    if result.is_empty() {
        result.push_str("(no output)");
    }

    if result.len() > MAX_OUTPUT_LEN {
        result.truncate(MAX_OUTPUT_LEN);
        result.push_str("\n... (truncated)");
    }

    result
}
