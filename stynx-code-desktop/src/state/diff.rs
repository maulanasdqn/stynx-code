#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug)]
pub struct DiffLine {
    pub kind: LineKind,
    pub text: String,
}

/// Line diff by longest common subsequence — the file edits it shows are a
/// tool's `old_string`/`new_string`, so inputs stay small.
pub fn compute(old: &[&str], new: &[&str]) -> Vec<DiffLine> {
    let (n, m) = (old.len(), new.len());
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[i] == new[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }

    let mut lines = Vec::with_capacity(n.max(m));
    let mut push = |kind, text: &str| lines.push(DiffLine { kind, text: text.to_string() });
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i] == new[j] {
            push(LineKind::Context, old[i]);
            i += 1;
            j += 1;
        } else if lcs[i + 1][j] >= lcs[i][j + 1] {
            push(LineKind::Removed, old[i]);
            i += 1;
        } else {
            push(LineKind::Added, new[j]);
            j += 1;
        }
    }
    for line in &old[i..] {
        push(LineKind::Removed, line);
    }
    for line in &new[j..] {
        push(LineKind::Added, line);
    }
    lines
}

/// A fenced diff block quoting the selected lines into the composer.
pub fn quote<'a>(file_path: &str, lines: impl IntoIterator<Item = &'a DiffLine>) -> String {
    let name = file_path.rsplit('/').next().unwrap_or(file_path);
    let body = lines
        .into_iter()
        .map(|line| match line.kind {
            LineKind::Added => format!("+{}", line.text),
            LineKind::Removed => format!("-{}", line.text),
            LineKind::Context => format!(" {}", line.text),
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("[diff: {name}]\n```diff\n{body}\n```\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_added_and_removed_lines() {
        let lines = compute(&["a", "b", "c"], &["a", "x", "c"]);
        let kinds: Vec<_> = lines.iter().map(|line| line.kind).collect();
        assert_eq!(kinds, [LineKind::Context, LineKind::Removed, LineKind::Added, LineKind::Context]);
        assert_eq!(lines[2].text, "x");
    }

    #[test]
    fn quotes_with_signs() {
        let lines = compute(&["a"], &["b"]);
        assert_eq!(quote("/x/y.rs", &lines), "[diff: y.rs]\n```diff\n-a\n+b\n```\n");
    }
}
