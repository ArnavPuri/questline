//! Lesson text with `backticked` parts shown as code.

use dioxus::prelude::*;

/// Splits text into (is_code, part) pairs. An unpaired backtick stays as text.
fn split_code(text: &str) -> Vec<(bool, &str)> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('`') {
        let Some((code, tail)) = after.split_once('`') else {
            break;
        };
        if !before.is_empty() {
            parts.push((false, before));
        }
        if !code.is_empty() {
            parts.push((true, code));
        }
        rest = tail;
    }
    if !rest.is_empty() {
        parts.push((false, rest));
    }
    parts
}

#[component]
pub fn InlineCode(text: String) -> Element {
    rsx! {
        for (is_code, part) in split_code(&text) {
            if is_code {
                code { class: "inline-code", "{part}" }
            } else {
                "{part}"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::split_code;

    #[test]
    fn backticked_parts_become_code() {
        assert_eq!(
            split_code("Run `cargo check` or `cargo run`."),
            [
                (false, "Run "),
                (true, "cargo check"),
                (false, " or "),
                (true, "cargo run"),
                (false, "."),
            ]
        );
    }

    #[test]
    fn plain_text_and_unpaired_backticks_are_kept() {
        assert_eq!(split_code("no code"), [(false, "no code")]);
        assert_eq!(split_code("a ` b"), [(false, "a ` b")]);
        assert!(split_code("").is_empty());
    }
}
