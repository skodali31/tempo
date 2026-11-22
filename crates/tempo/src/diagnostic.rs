//! Error messages that point at the exact place in the rules file.

use std::fmt;

/// A range of the source text. `line` and `col` are 1-based and refer to `start`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: u32,
    pub col: u32,
}

impl Span {
    /// The start of the file, for problems that belong to no particular line.
    pub const FILE_START: Span = Span {
        start: 0,
        end: 0,
        line: 1,
        col: 1,
    };

    /// From the start of `self` to the end of `other`.
    pub fn to(self, other: Span) -> Span {
        Span {
            end: other.end,
            ..self
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    pub span: Span,
    /// Short text printed next to the underlined code.
    pub label: Option<String>,
    /// A suggestion printed below.
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn new(message: impl Into<String>, span: Span) -> Diagnostic {
        Diagnostic {
            message: message.into(),
            span,
            label: None,
            help: None,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Diagnostic {
        self.label = Some(label.into());
        self
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Diagnostic {
        self.help = Some(help.into());
        self
    }

    /// Adds "did you mean ...?" when `word` is a likely typo of one of `options`.
    pub fn suggest(self, word: &str, options: &[&str]) -> Diagnostic {
        match did_you_mean(word, options) {
            Some(s) => self.with_help(format!("did you mean '{s}'?")),
            None => self,
        }
    }

    /// Formats the error with the offending line underlined:
    ///
    /// ```text
    /// error: expected a direction, found 'diagnol'
    ///  --> chess.tempo:7:9
    ///   |
    /// 7 |   slide diagnol
    ///   |         ^^^^^^^
    ///   = help: did you mean 'diagonal'?
    /// ```
    pub fn render(&self, source: &str, path: &str) -> String {
        let line_no = self.span.line as usize;
        let line = source.lines().nth(line_no.saturating_sub(1)).unwrap_or("");
        let pad = " ".repeat(line_no.to_string().len());
        let col = self.span.col as usize - 1;
        let width = source
            .get(self.span.start..self.span.end)
            .map_or(1, |s| s.chars().take_while(|&c| c != '\n').count())
            .clamp(1, line.chars().count().saturating_sub(col).max(1));

        let mut out = format!(
            "error: {}\n{pad}--> {path}:{}:{}\n{pad} |\n{line_no} | {line}\n{pad} | {}{}",
            self.message,
            self.span.line,
            self.span.col,
            " ".repeat(col),
            "^".repeat(width),
        );
        if let Some(label) = &self.label {
            out.push(' ');
            out.push_str(label);
        }
        if let Some(help) = &self.help {
            out.push_str(&format!("\n{pad} = help: {help}"));
        }
        out
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.span.line, self.span.col, self.message)
    }
}

/// The closest option within a small edit distance, for typo suggestions.
pub fn did_you_mean<'a>(word: &str, options: &[&'a str]) -> Option<&'a str> {
    // Short words allow one edit; longer ones two or three (a swapped pair counts as two).
    let limit = if word.len() <= 3 {
        1
    } else {
        (word.len() / 3).clamp(2, 3)
    };
    options
        .iter()
        .map(|&o| (edit_distance(word, o), o))
        .filter(|&(d, _)| d <= limit)
        .min_by_key(|&(d, _)| d)
        .map(|(_, o)| o)
}

/// Levenshtein distance (insertions, deletions, substitutions).
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, &cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestions() {
        let options = ["piece", "board", "setup"];
        assert_eq!(did_you_mean("peice", &options), Some("piece"));
        assert_eq!(did_you_mean("bord", &options), Some("board"));
        assert_eq!(did_you_mean("banana", &options), None);
    }

    #[test]
    fn render_underlines_the_span() {
        let src = "board 8 by 8\npiece knight N { lep (1, 2) }\n";
        let span = Span {
            start: 30,
            end: 33,
            line: 2,
            col: 18,
        };
        let d = Diagnostic::new("unknown move 'lep'", span)
            .with_label("here")
            .suggest("lep", &["leap", "step"]);
        assert_eq!(
            d.render(src, "x.tempo"),
            "error: unknown move 'lep'\n --> x.tempo:2:18\n  |\n2 | piece knight N { lep (1, 2) }\n  |                  ^^^ here\n  = help: did you mean 'leap'?"
        );
    }
}
