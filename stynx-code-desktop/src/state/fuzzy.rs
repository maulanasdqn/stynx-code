/// Scores `candidate` (a path) against `query`; 0 means no match. File-name
/// prefix and substring hits rank above scattered subsequence matches.
pub fn score(query: &str, candidate: &str) -> f32 {
    if query.is_empty() {
        return 1.0;
    }
    let query = query.to_lowercase();
    let lower = candidate.to_lowercase();
    let file = lower.rsplit('/').next().unwrap_or(&lower);
    if file.starts_with(&query) {
        return 1000.0 - file.len() as f32;
    }
    if file.contains(&query) {
        return 800.0 - file.len() as f32;
    }
    let chars: Vec<char> = lower.chars().collect();
    let mut score = 0.0;
    let mut last: Option<usize> = None;
    for wanted in query.chars() {
        let start = last.map_or(0, |at| at + 1);
        let Some(at) = chars[start.min(chars.len())..].iter().position(|c| *c == wanted).map(|i| i + start) else {
            return 0.0;
        };
        score += if last.is_some_and(|last| at == last + 1) { 6.0 } else { 1.0 };
        if at == 0 || matches!(chars[at - 1], '/' | '_' | '-') {
            score += 4.0;
        }
        last = Some(at);
    }
    score + 100.0 - (chars.len().min(100) as f32) / 10.0
}

pub fn filter<'a>(query: &str, candidates: &'a [String], limit: usize) -> Vec<&'a String> {
    let query = query.trim();
    let mut scored: Vec<(f32, &String)> = candidates
        .iter()
        .map(|path| (score(query, path), path))
        .filter(|(score, _)| *score > 0.0)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, path)| path).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_file_name_matches() {
        let files = vec!["src/ui/root.rs".to_string(), "src/router.rs".to_string(), "README.md".to_string()];
        let hits = filter("rou", &files, 10);
        assert_eq!(hits[0], "src/router.rs");
        assert_eq!(filter("srr", &files, 10).len(), 2);
        assert!(filter("zzz", &files, 10).is_empty());
    }
}
