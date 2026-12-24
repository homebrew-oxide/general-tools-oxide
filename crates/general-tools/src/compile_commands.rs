// SPDX-License-Identifier: GPL-3.0-or-later

//! Collects the compiler calls of a build in `compile_commands.json`.

use std::fmt::Write;

/// The text of a JSON string. Upstream escapes only quotes, so a backslash broke the file.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                // Writing to a `String` cannot fail.
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// One entry, with the comma or bracket in front of it.
pub fn entry(first: bool, directory: &str, command: &str, arguments: &str, file: &str) -> String {
    format!(
        "{}\n{{\n  \"directory\": \"{}\",\n  \"command\": \"{} {}\",\n  \"file\": \"{}\"\n}}\n",
        if first { '[' } else { ',' },
        escape(directory),
        escape(command),
        escape(arguments),
        escape(file),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries() {
        assert_eq!(
            entry(true, "/d", "/bin/cc", "-DX=\"a\\b\"", "m.c"),
            "[\n{\n  \"directory\": \"/d\",\n  \"command\": \"/bin/cc -DX=\\\"a\\\\b\\\"\",\n  \
             \"file\": \"m.c\"\n}\n"
        );
        assert!(entry(false, "", "", "", "").starts_with(",\n{"));
        assert_eq!(escape("\u{1}\n"), "\\u0001\\n");
    }
}
