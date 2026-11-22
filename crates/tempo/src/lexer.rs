//! Splits a rules file into tokens: words, numbers, quoted strings, and punctuation.
//!
//! Words may contain letters, digits, `_`, and `-` (so `forward-diagonal` and `e4` are
//! single words). `#` starts a comment that runs to the end of the line.

use crate::diagnostic::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Word(String),
    Number(u32),
    Str(String),
    LBrace,
    RBrace,
    LParen,
    RParen,
    Comma,
    Eof,
}

impl TokenKind {
    /// How the token is named in error messages.
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Word(w) => format!("'{w}'"),
            TokenKind::Number(n) => format!("the number {n}"),
            TokenKind::Str(_) => "a quoted string".into(),
            TokenKind::LBrace => "'{'".into(),
            TokenKind::RBrace => "'}'".into(),
            TokenKind::LParen => "'('".into(),
            TokenKind::RParen => "')'".into(),
            TokenKind::Comma => "','".into(),
            TokenKind::Eof => "the end of the file".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let chars: Vec<(usize, char)> = source.char_indices().collect();
    let byte_at = |i: usize| chars.get(i).map_or(source.len(), |&(b, _)| b);
    let mut tokens = Vec::new();
    let (mut i, mut line, mut col) = (0, 1u32, 1u32);

    while i < chars.len() {
        let c = chars[i].1;
        let start = i;
        let span_to = |end: usize| Span {
            start: byte_at(start),
            end: byte_at(end),
            line,
            col,
        };

        let (kind, end) = match c {
            '\n' => {
                i += 1;
                line += 1;
                col = 1;
                continue;
            }
            c if c.is_whitespace() => {
                i += 1;
                col += 1;
                continue;
            }
            '#' => {
                while i < chars.len() && chars[i].1 != '\n' {
                    i += 1;
                }
                continue;
            }
            '{' => (TokenKind::LBrace, i + 1),
            '}' => (TokenKind::RBrace, i + 1),
            '(' => (TokenKind::LParen, i + 1),
            ')' => (TokenKind::RParen, i + 1),
            ',' => (TokenKind::Comma, i + 1),
            '"' => {
                let mut j = i + 1;
                while j < chars.len() && !matches!(chars[j].1, '"' | '\n') {
                    j += 1;
                }
                if j == chars.len() || chars[j].1 == '\n' {
                    return Err(
                        Diagnostic::new("this string is never closed", span_to(i + 1))
                            .with_label("the string starts here")
                            .with_help("add a closing '\"' on the same line"),
                    );
                }
                let text = chars[i + 1..j].iter().map(|&(_, c)| c).collect();
                (TokenKind::Str(text), j + 1)
            }
            c if c.is_ascii_digit() => {
                let mut j = i;
                while j < chars.len() && chars[j].1.is_ascii_digit() {
                    j += 1;
                }
                let text = &source[byte_at(i)..byte_at(j)];
                let Ok(n) = text.parse() else {
                    return Err(Diagnostic::new("this number is too large", span_to(j)));
                };
                (TokenKind::Number(n), j)
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut j = i;
                while j < chars.len()
                    && matches!(chars[j].1, 'a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '-')
                {
                    j += 1;
                }
                (
                    TokenKind::Word(source[byte_at(i)..byte_at(j)].to_string()),
                    j,
                )
            }
            other => {
                return Err(Diagnostic::new(
                    format!("unexpected character '{other}'"),
                    span_to(i + 1),
                )
                .with_label("Tempo doesn't use this character"));
            }
        };
        tokens.push(Token {
            kind,
            span: span_to(end),
        });
        col += (end - i) as u32;
        i = end;
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span {
            start: source.len(),
            end: source.len(),
            line,
            col,
        },
    });
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        lex(src).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn words_numbers_strings_and_punctuation() {
        use TokenKind::*;
        assert_eq!(
            kinds("game \"Chess\" # comment\nleap (1, 2) forward-diagonal e4 {}"),
            vec![
                Word("game".into()),
                Str("Chess".into()),
                Word("leap".into()),
                LParen,
                Number(1),
                Comma,
                Number(2),
                RParen,
                Word("forward-diagonal".into()),
                Word("e4".into()),
                LBrace,
                RBrace,
                Eof,
            ]
        );
    }

    #[test]
    fn positions_are_one_based() {
        let tokens = lex("board 8\n  piece").unwrap();
        let pos: Vec<(u32, u32)> = tokens.iter().map(|t| (t.span.line, t.span.col)).collect();
        assert_eq!(pos, vec![(1, 1), (1, 7), (2, 3), (2, 8)]);
    }

    #[test]
    fn errors() {
        let e = lex("game \"Chess\nboard").unwrap_err();
        assert_eq!((e.span.line, e.span.col), (1, 6));
        assert!(e.message.contains("never closed"));

        let e = lex("board 8 @").unwrap_err();
        assert_eq!((e.span.line, e.span.col), (1, 9));
    }
}
