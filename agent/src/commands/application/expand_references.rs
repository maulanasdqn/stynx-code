use regex::Regex;
use std::sync::LazyLock;

const FILE_REF_PATTERN: &str = r"(?:^|\s)@([\w./\-~]+)";

static FILE_REF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(FILE_REF_PATTERN).unwrap_or_else(|err| {
        panic!("Failed to compile the file reference pattern {FILE_REF_PATTERN:?}: {err}. Fix FILE_REF_PATTERN.")
    })
});

const MAX_FILE_SIZE: u64 = 100 * 1024;

const MAX_IMAGE_SIZE: u64 = 5 * 1024 * 1024;

static IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp"];

pub fn expand_file_references(input: &str) -> String {
    let mut file_blocks = Vec::new();

    for cap in FILE_REF_RE.captures_iter(input) {
        let path_text = match cap.get(1) {
            Some(m) => m.as_str(),
            None => continue,
        };

        let path = std::path::Path::new(path_text);

        let metadata = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(_) => continue,
        };

        if !metadata.is_file() || metadata.len() > MAX_FILE_SIZE {
            continue;
        }

        let contents = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        file_blocks.push(format!(
            "<file path=\"{path_text}\">{contents}</file>"
        ));
    }

    if file_blocks.is_empty() {
        return input.to_string();
    }

    let mut result = input.to_string();
    for block in file_blocks {
        result.push_str("\n\n");
        result.push_str(&block);
    }
    result
}

pub fn expand_message_content(input: &str) -> Vec<stynx_core::ContentBlock> {
    let mut text = input.to_string();
    let mut text_file_blocks: Vec<String> = Vec::new();
    let mut image_blocks: Vec<stynx_core::ContentBlock> = Vec::new();

    for cap in FILE_REF_RE.captures_iter(input) {
        let path_text = match cap.get(1) {
            Some(m) => m.as_str(),
            None => continue,
        };
        match load_mention(path_text) {
            Some(MentionContent::Image(block)) => image_blocks.push(block),
            Some(MentionContent::Text(block)) => text_file_blocks.push(block),
            None => {}
        }
    }

    for block in text_file_blocks {
        text.push_str("\n\n");
        text.push_str(&block);
    }

    let mut result: Vec<stynx_core::ContentBlock> =
        vec![stynx_core::ContentBlock::Text { text }];
    result.extend(image_blocks);
    result
}

enum MentionContent {
    Image(stynx_core::ContentBlock),
    Text(String),
}

fn load_mention(path_text: &str) -> Option<MentionContent> {
    let path = std::path::Path::new(path_text);
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() { return None; }

    let ext = path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if IMAGE_EXTS.contains(&ext.as_str()) {
        if metadata.len() > MAX_IMAGE_SIZE { return None; }
        return load_image_block(path, &ext).map(MentionContent::Image);
    }
    if metadata.len() > MAX_FILE_SIZE { return None; }
    load_text_block(path_text).map(MentionContent::Text)
}

fn load_image_block(path: &std::path::Path, ext: &str) -> Option<stynx_core::ContentBlock> {
    use base64::Engine;

    let image_bytes = std::fs::read(path).ok()?;
    let media_type = match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "gif"  => "image/gif",
        "webp" => "image/webp",
        _      => "image/png",
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(&image_bytes);
    Some(stynx_core::ContentBlock::Image {
        media_type: media_type.to_string(),
        data: encoded,
    })
}

fn load_text_block(path_text: &str) -> Option<String> {
    let contents = std::fs::read_to_string(std::path::Path::new(path_text)).ok()?;
    Some(format!("<file path=\"{path_text}\">{contents}</file>"))
}
