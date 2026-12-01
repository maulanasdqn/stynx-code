pub struct BenchTask {
    pub id: &'static str,
    pub category: &'static str,
    pub prompt: &'static str,
    pub rubric: &'static str,
}

pub const BENCH_TASKS: &[BenchTask] = &[
    BenchTask {
        id: "palindrome",
        category: "coding",
        prompt: "Write a single Rust function with the exact signature \
`fn is_palindrome(s: &str) -> bool` that returns true if `s` reads the same \
forwards and backwards, ignoring ASCII case and skipping every character that \
is not alphanumeric. Output only the function — no main, no tests, no prose.",
        rubric: "10 = correct logic, ignores case, skips non-alphanumeric, \
compiles as-is, idiomatic Rust. Deduct for: wrong/edge-case bugs, not skipping \
punctuation, case sensitivity, won't compile, extraneous code beyond the function.",
    },
    BenchTask {
        id: "binary-search",
        category: "algorithm",
        prompt: "Implement binary search in Rust with the signature \
`fn binary_search(haystack: &[i32], needle: i32) -> Option<usize>` returning \
the index of `needle` if present, else None. The slice is sorted ascending. \
Output only the function.",
        rubric: "10 = O(log n), correct on empty/one-element/not-found/duplicate \
inputs, no overflow in midpoint calc, compiles. Deduct for off-by-one bugs, \
linear scan, overflow (lo+hi)/2 on large indices, won't compile.",
    },
    BenchTask {
        id: "find-bug",
        category: "debugging",
        prompt: "This Rust function should return the maximum of a slice but has \
a bug:\n\n```rust\nfn max(xs: &[i32]) -> i32 {\n    let mut m = 0;\n    for &x in xs {\n        if x > m { m = x; }\n    }\n    m\n}\n```\n\nState the bug in one sentence, then give the corrected function.",
        rubric: "10 = correctly identifies that initializing to 0 breaks all-negative \
slices (and ideally the empty-slice case), and the fix is correct (e.g. returns \
Option or initializes from the first element). Deduct for missing the real bug, \
wrong explanation, or a fix that still fails on negatives/empty.",
    },
    BenchTask {
        id: "git-undo",
        category: "instruction-following",
        prompt: "Output exactly the git command(s) to undo the most recent commit \
while KEEPING its changes staged in the index. Output only the command(s), one \
per line, with no explanation, no backticks, and no extra commands.",
        rubric: "10 = exactly `git reset --soft HEAD~1` (or equivalent like \
`git reset --soft HEAD^`), nothing else, no prose. Deduct heavily for `--hard`, \
`--mixed`/default reset (unstages), any extra commands, or added explanation \
that violates the 'commands only' instruction.",
    },
    BenchTask {
        id: "logic",
        category: "reasoning",
        prompt: "A bat and a ball cost $1.10 in total. The bat costs $1.00 more \
than the ball. How much does the ball cost? Give the number and a one-line \
justification.",
        rubric: "10 = $0.05 (5 cents) with correct reasoning (ball + bat where \
bat = ball + 1.00, so 2*ball + 1.00 = 1.10). Score 0 for the intuitive-wrong \
answer of $0.10. Deduct for right number but incoherent justification.",
    },
    BenchTask {
        id: "refactor",
        category: "refactor",
        prompt: "Simplify this Rust without changing behavior, and output only the \
simplified function:\n\n```rust\nfn count_even(xs: &[i32]) -> i32 {\n    let mut c = 0;\n    let mut i = 0;\n    while i < xs.len() {\n        if xs[i] % 2 == 0 {\n            c = c + 1;\n        }\n        i = i + 1;\n    }\n    return c;\n}\n```",
        rubric: "10 = idiomatic iterator chain (e.g. \
`xs.iter().filter(|x| *x % 2 == 0).count() as i32`), behavior preserved, \
compiles, no leftover imperative scaffolding. Deduct for behavior changes, \
non-compiling code, or only cosmetic edits.",
    },
];
