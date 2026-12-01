pub fn extract_parent(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}

pub fn extract_name(path: &str) -> &str {
    path.rfind('/').map_or(path, |at| &path[at + 1..])
}

type LanguageTable = &'static [(&'static [&'static str], &'static str)];

const FILE_NAME_LANGUAGES: LanguageTable = &[
    (&["makefile", "gnumakefile"], "make"),
    (&["cmakelists.txt"], "cmake"),
    (&["dockerfile"], "bash"),
];

const EXTENSION_LANGUAGES: LanguageTable = &[
    (&["rs"], "rust"),
    (&["js", "mjs", "cjs", "jsx"], "javascript"),
    (&["ts", "mts", "cts"], "typescript"),
    (&["tsx"], "tsx"),
    (&["json", "jsonc", "json5"], "json"),
    (&["md", "mdx", "markdown"], "markdown"),
    (&["toml"], "toml"),
    (&["yaml", "yml"], "yaml"),
    (&["py", "pyi"], "python"),
    (&["rb"], "ruby"),
    (&["go"], "go"),
    (&["c", "h"], "c"),
    (&["cc", "cpp", "cxx", "hpp", "hh", "hxx"], "cpp"),
    (&["cs"], "csharp"),
    (&["java"], "java"),
    (&["kt", "kts"], "kotlin"),
    (&["swift"], "swift"),
    (&["sh", "bash", "zsh", "fish"], "bash"),
    (&["html", "htm"], "html"),
    (&["css", "scss", "less"], "css"),
    (&["sql"], "sql"),
    (&["lua"], "lua"),
    (&["ex", "exs"], "elixir"),
    (&["php"], "php"),
    (&["proto"], "proto"),
    (&["scala", "sc"], "scala"),
    (&["zig"], "zig"),
    (&["svelte"], "svelte"),
    (&["astro"], "astro"),
    (&["graphql", "gql"], "graphql"),
    (&["erb"], "erb"),
    (&["ejs"], "ejs"),
    (&["diff", "patch"], "diff"),
    (&["cmake"], "cmake"),
];

pub fn detect_language(path: &str) -> &'static str {
    let name = extract_name(path).to_ascii_lowercase();
    if let Some(language) = find_language(FILE_NAME_LANGUAGES, &name) {
        return language;
    }
    let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
    find_language(EXTENSION_LANGUAGES, extension).unwrap_or("text")
}

fn find_language(table: LanguageTable, key: &str) -> Option<&'static str> {
    table.iter().find(|(keys, _)| keys.contains(&key)).map(|(_, language)| *language)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_languages_follow_extensions() {
        assert_eq!(detect_language("src/main.rs"), "rust");
        assert_eq!(detect_language("web/App.TSX"), "tsx");
        assert_eq!(detect_language("Makefile"), "make");
        assert_eq!(detect_language("notes"), "text");
    }

    #[test]
    fn test_paths_split_into_parent_and_name() {
        assert_eq!(extract_parent("a/b/c.rs"), "a/b");
        assert_eq!(extract_parent("c.rs"), "");
        assert_eq!(extract_name("a/b/c.rs"), "c.rs");
    }
}
