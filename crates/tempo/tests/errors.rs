//! Each file in `tests/errors/` is a broken rules file whose first line says where the
//! first error should point and what it should say:
//!
//! ```text
//! # expect line 5: did you mean 'diagonal'?
//! ```
//!
//! The text must appear somewhere in the rendered error (message, label, or help).

use std::fs;
use std::path::Path;

#[test]
fn every_broken_file_gives_the_expected_error() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/errors");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "tempo"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 20, "expected at least 20 broken files");

    let mut failures = Vec::new();
    for path in &paths {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = fs::read_to_string(path).unwrap();
        let header = source.lines().next().unwrap_or("");
        let (line, text) = header
            .strip_prefix("# expect line ")
            .and_then(|rest| rest.split_once(": "))
            .unwrap_or_else(|| panic!("{name}: bad header '{header}'"));
        let line: u32 = line.parse().unwrap();

        match tempo::compile(&source) {
            Ok(_) => failures.push(format!("{name}: compiled without errors")),
            Err(errors) => {
                let first = &errors[0];
                let rendered = first.render(&source, &name);
                if first.span.line != line || !rendered.contains(text) {
                    failures.push(format!(
                        "{name}: wanted line {line} containing '{text}', got:\n{rendered}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
}
