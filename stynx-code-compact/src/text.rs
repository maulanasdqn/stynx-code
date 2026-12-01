pub fn safe_truncate(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests {
    use super::safe_truncate;

    #[test]
    fn test_boundary_safe_on_multibyte() {
        let multibyte_text = "ab⚡cd";
        assert_eq!(safe_truncate(multibyte_text, 3), "ab");
        assert_eq!(safe_truncate(multibyte_text, 5), "ab⚡");
        assert_eq!(safe_truncate(multibyte_text, 100), multibyte_text);
    }
}
