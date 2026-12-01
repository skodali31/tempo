//! Recursive-descent parser: one function per grammar rule, each reading tokens left to
//! right and calling the functions for the parts inside it.
//!
//! ```text
//! file      = item*
//! item      = "game" STRING
//!           | "board" NUMBER "by" NUMBER
//!           | "piece" WORD WORD "{" piece_stmt* "}"
//!           | "setup" STRING
//!           | "castle" WORD "king" SQUARE SQUARE "rook" SQUARE SQUARE
//!           | "rule" ( "en-passant" | "forced-captures"
//!                    | "explosions" ["radius" NUMBER] ["spare" WORD+] )
//!           | "win" "by" ( "checkmate" | "no-moves" | "capturing" WORD
//!                        | "reaching" SQUARE+ "with" WORD )
//!           | "draw" "by" ( "stalemate" | "repetition" | "fifty-moves" )
//! piece_stmt = "step" direction+ [NUMBER] modifier*
//!           | "slide" direction+ ["up" "to" NUMBER] modifier*
//!           | "leap" "(" NUMBER "," NUMBER ")" modifier*
//!           | "royal"
//!           | "promote" "on" "rank" NUMBER "to" WORD+
//! modifier  = "quiet" | "capture" | "from" "rank" NUMBER
//! ```
//!
//! Every statement starts with a keyword, so the parser always knows what comes next
//! from one token, and no line endings or semicolons are needed. It stops at the first
//! syntax error; the checker reports all of the meaning-level errors at once.

use crate::ast::*;
use crate::diagnostic::{Diagnostic, Span};
use crate::lexer::{Token, TokenKind, lex};

const ITEM_KEYWORDS: &[&str] = &[
    "game", "board", "piece", "setup", "castle", "rule", "win", "draw",
];
const PIECE_KEYWORDS: &[&str] = &["step", "slide", "leap", "royal", "promote"];
const MODIFIERS: &[&str] = &["quiet", "capture", "from"];
const RULES: &[&str] = &["en-passant", "forced-captures", "explosions"];
const WIN_CONDITIONS: &[&str] = &["checkmate", "no-moves", "capturing", "reaching"];
const DRAW_CONDITIONS: &[&str] = &["stalemate", "repetition", "fifty-moves"];

pub fn parse(source: &str) -> Result<File> {
    let mut p = Parser {
        tokens: lex(source)?,
        pos: 0,
        prev: Span::FILE_START,
    };
    let mut items = Vec::new();
    while p.peek().kind != TokenKind::Eof {
        items.push(p.item()?);
    }
    Ok(File { items })
}

/// Parses a square name like `e4` into 0-based (file, rank). Files run a to p and ranks
/// 1 to 16, the largest board Tempo allows.
pub fn parse_square(word: &str) -> Option<Square> {
    let mut chars = word.chars();
    let file = chars.next().filter(|c| ('a'..='p').contains(c))?;
    let rank: u8 = chars
        .as_str()
        .parse()
        .ok()
        .filter(|r| (1..=16).contains(r))?;
    if chars.as_str().starts_with('0') {
        return None;
    }
    Some((file as u8 - b'a', rank - 1))
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    /// Span of the last token consumed, for statement spans.
    prev: Span,
}

type Result<T> = std::result::Result<T, Diagnostic>;

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_word(&self) -> Option<&str> {
        match &self.peek().kind {
            TokenKind::Word(w) => Some(w),
            _ => None,
        }
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens[self.pos].clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        self.prev = token.span;
        token
    }

    fn unexpected(&self, expected: &str) -> Diagnostic {
        let t = self.peek();
        Diagnostic::new(
            format!("expected {expected}, found {}", t.kind.describe()),
            t.span,
        )
    }

    fn eat_keyword(&mut self, keyword: &str) -> Option<Span> {
        (self.peek_word() == Some(keyword)).then(|| self.bump().span)
    }

    /// `example` shows the whole construct, used in the error if the keyword is missing.
    fn expect_keyword(&mut self, keyword: &str, example: &str) -> Result<Span> {
        self.eat_keyword(keyword).ok_or_else(|| {
            self.unexpected(&format!("'{keyword}'"))
                .with_help(format!("write it like '{example}'"))
        })
    }

    fn expect_token(&mut self, kind: TokenKind, example: &str) -> Result<Span> {
        if self.peek().kind == kind {
            Ok(self.bump().span)
        } else {
            Err(self
                .unexpected(&kind.describe())
                .with_help(format!("write it like '{example}'")))
        }
    }

    fn expect_word(&mut self, what: &str) -> Result<Spanned<String>> {
        match self.peek().kind.clone() {
            TokenKind::Word(w) => Ok(Spanned::new(w, self.bump().span)),
            _ => Err(self.unexpected(what)),
        }
    }

    fn expect_number(&mut self, what: &str) -> Result<Spanned<u32>> {
        match self.peek().kind {
            TokenKind::Number(n) => Ok(Spanned::new(n, self.bump().span)),
            _ => Err(self.unexpected(what)),
        }
    }

    fn expect_str(&mut self, what: &str) -> Result<Spanned<String>> {
        match self.peek().kind.clone() {
            TokenKind::Str(s) => Ok(Spanned::new(s, self.bump().span)),
            _ => Err(self.unexpected(what)),
        }
    }

    fn expect_square(&mut self, what: &str) -> Result<Spanned<Square>> {
        let word = self.expect_word(what)?;
        match parse_square(&word.node) {
            Some(sq) => Ok(Spanned::new(sq, word.span)),
            None => Err(
                Diagnostic::new(format!("'{}' isn't a square", word.node), word.span)
                    .with_help("a square is a file letter then a rank number, like 'e1'"),
            ),
        }
    }

    /// One or more piece names, stopping at the next keyword or non-word.
    fn names(&mut self, what: &str) -> Result<Vec<Spanned<String>>> {
        let mut names = Vec::new();
        while let Some(w) = self.peek_word() {
            if PIECE_KEYWORDS.contains(&w) || ITEM_KEYWORDS.contains(&w) || w == "spare" {
                break;
            }
            names.push(self.expect_word(what)?);
        }
        if names.is_empty() {
            return Err(self.unexpected(what));
        }
        Ok(names)
    }

    fn item(&mut self) -> Result<Item> {
        let token = self.peek().clone();
        let TokenKind::Word(word) = &token.kind else {
            return Err(self
                .unexpected("a keyword such as 'piece' or 'board'")
                .with_help(format!(
                    "lines start with one of: {}",
                    ITEM_KEYWORDS.join(", ")
                )));
        };
        let kind = match word.as_str() {
            "game" => {
                self.bump();
                ItemKind::Game(self.expect_str("the game's name in quotes, like \"Chess\"")?)
            }
            "board" => {
                self.bump();
                let width = self.expect_number("the board's width, like 'board 8 by 8'")?;
                self.expect_keyword("by", "board 8 by 8")?;
                let height = self.expect_number("the board's height, like 'board 8 by 8'")?;
                ItemKind::Board { width, height }
            }
            "piece" => {
                self.bump();
                ItemKind::Piece(self.piece()?)
            }
            "setup" => {
                self.bump();
                ItemKind::Setup(self.expect_str("the starting position in quotes")?)
            }
            "castle" => {
                self.bump();
                ItemKind::Castle(self.castle()?)
            }
            "rule" => {
                self.bump();
                ItemKind::Rule(self.rule()?)
            }
            "win" => {
                self.bump();
                ItemKind::Win(self.win()?)
            }
            "draw" => {
                self.bump();
                ItemKind::Draw(self.draw()?)
            }
            other => {
                return Err(Diagnostic::new(
                    format!("'{other}' isn't a Tempo keyword"),
                    token.span,
                )
                .with_label("expected a keyword such as 'piece' or 'board'")
                .suggest(other, ITEM_KEYWORDS));
            }
        };
        Ok(Item {
            kind,
            span: token.span,
        })
    }

    fn piece(&mut self) -> Result<PieceDef> {
        let name = self.expect_word("the piece's name, like 'piece knight N'")?;
        let symbol = self.expect_word("the piece's one-letter symbol, like 'piece knight N'")?;
        let open = self.expect_token(TokenKind::LBrace, "piece knight N { leap (1, 2) }")?;
        let unclosed = |at: &Token| {
            Diagnostic::new(
                format!("piece '{}' is missing its closing '}}'", name.node),
                open,
            )
            .with_label("this '{' is never closed")
            .with_help(match &at.kind {
                TokenKind::Eof => "add '}' after the piece's last move".to_string(),
                kind => format!(
                    "add '}}' before the {} on line {}",
                    kind.describe(),
                    at.span.line
                ),
            })
        };

        let mut body = Vec::new();
        loop {
            let token = self.peek().clone();
            match &token.kind {
                TokenKind::RBrace => {
                    self.bump();
                    break;
                }
                TokenKind::Eof => return Err(unclosed(&token)),
                TokenKind::Word(w) if PIECE_KEYWORDS.contains(&w.as_str()) => {
                    body.push(self.piece_stmt()?);
                }
                TokenKind::Word(w) if ITEM_KEYWORDS.contains(&w.as_str()) => {
                    return Err(unclosed(&token));
                }
                TokenKind::Word(w) => {
                    let options: Vec<&str> = PIECE_KEYWORDS
                        .iter()
                        .chain(MODIFIERS)
                        .chain(&Direction::NAMES)
                        .copied()
                        .collect();
                    return Err(Diagnostic::new(
                        format!("'{w}' isn't something a piece can do"),
                        token.span,
                    )
                    .with_label("expected step, slide, leap, royal, or promote")
                    .suggest(w, &options));
                }
                _ => return Err(self.unexpected("a move such as 'step', 'slide', or 'leap'")),
            }
        }
        Ok(PieceDef { name, symbol, body })
    }

    fn piece_stmt(&mut self) -> Result<Spanned<PieceStmt>> {
        let keyword = self.bump();
        let TokenKind::Word(word) = &keyword.kind else {
            unreachable!("piece_stmt is only called on a keyword");
        };
        let stmt = match word.as_str() {
            "royal" => PieceStmt::Royal,
            "promote" => {
                let example = "promote on rank 8 to queen rook";
                self.expect_keyword("on", example)?;
                self.expect_keyword("rank", example)?;
                let rank = self.expect_number("a rank number")?;
                self.expect_keyword("to", example)?;
                let to = self.names("the pieces it can promote to")?;
                PieceStmt::Promote { rank, to }
            }
            "step" => {
                let dirs = self.directions()?;
                let distance = match self.peek().kind {
                    TokenKind::Number(n) => Some(Spanned::new(n, self.bump().span)),
                    _ => None,
                };
                PieceStmt::Move(self.modifiers(Shape::Step { dirs, distance })?)
            }
            "slide" => {
                let dirs = self.directions()?;
                let limit = match self.eat_keyword("up") {
                    Some(_) => {
                        self.expect_keyword("to", "slide forward up to 2")?;
                        Some(self.expect_number("how many squares, like 'up to 2'")?)
                    }
                    None => None,
                };
                PieceStmt::Move(self.modifiers(Shape::Slide { dirs, limit })?)
            }
            "leap" => {
                let example = "leap (1, 2)";
                self.expect_token(TokenKind::LParen, example)?;
                let dx = self.expect_number("a number, like 'leap (1, 2)'")?;
                self.expect_token(TokenKind::Comma, example)?;
                let dy = self.expect_number("a number, like 'leap (1, 2)'")?;
                self.expect_token(TokenKind::RParen, example)?;
                PieceStmt::Move(self.modifiers(Shape::Leap { dx, dy })?)
            }
            _ => unreachable!("piece_stmt is only called on a piece keyword"),
        };
        Ok(Spanned::new(stmt, keyword.span.to(self.prev)))
    }

    fn directions(&mut self) -> Result<Vec<Spanned<Direction>>> {
        let mut dirs = Vec::new();
        while let Some(d) = self.peek_word().and_then(Direction::from_name) {
            dirs.push(Spanned::new(d, self.bump().span));
        }
        if dirs.is_empty() {
            let mut err = self.unexpected("a direction");
            err = match self.peek_word() {
                Some(w) if crate::diagnostic::did_you_mean(w, &Direction::NAMES).is_some() => {
                    err.suggest(w, &Direction::NAMES)
                }
                _ => err.with_help(format!("directions are: {}", Direction::NAMES.join(", "))),
            };
            return Err(err);
        }
        Ok(dirs)
    }

    fn modifiers(&mut self, shape: Shape) -> Result<MoveDef> {
        let mut m = MoveDef {
            shape,
            quiet: None,
            capture: None,
            from_rank: None,
        };
        loop {
            if let Some(span) = self.eat_keyword("quiet") {
                m.quiet = Some(span);
            } else if let Some(span) = self.eat_keyword("capture") {
                m.capture = Some(span);
            } else if self.eat_keyword("from").is_some() {
                self.expect_keyword("rank", "from rank 2")?;
                m.from_rank = Some(self.expect_number("a rank number, like 'from rank 2'")?);
            } else {
                return Ok(m);
            }
        }
    }

    fn castle(&mut self) -> Result<CastleDef> {
        let example = "castle kingside king e1 g1 rook h1 f1";
        let name = self.expect_word("a name for the castling move, like 'kingside'")?;
        self.expect_keyword("king", example)?;
        let king_from = self.expect_square("the king's starting square")?;
        let king_to = self.expect_square("the king's landing square")?;
        self.expect_keyword("rook", example)?;
        let rook_from = self.expect_square("the rook's starting square")?;
        let rook_to = self.expect_square("the rook's landing square")?;
        Ok(CastleDef {
            name,
            king_from,
            king_to,
            rook_from,
            rook_to,
        })
    }

    fn rule(&mut self) -> Result<RuleDef> {
        let name = self.expect_word("a rule name, like 'en-passant'")?;
        Ok(match name.node.as_str() {
            "en-passant" => RuleDef::EnPassant,
            "forced-captures" => RuleDef::ForcedCaptures,
            "explosions" => {
                let radius = match self.eat_keyword("radius") {
                    Some(_) => Some(self.expect_number("the explosion radius, like 'radius 1'")?),
                    None => None,
                };
                let spare = match self.eat_keyword("spare") {
                    Some(_) => self.names("the pieces explosions don't destroy")?,
                    None => Vec::new(),
                };
                RuleDef::Explosions { radius, spare }
            }
            other => {
                let err = Diagnostic::new(format!("there's no rule called '{other}'"), name.span);
                return Err(if crate::diagnostic::did_you_mean(other, RULES).is_some() {
                    err.suggest(other, RULES)
                } else {
                    err.with_help(format!("rules are: {}", RULES.join(", ")))
                });
            }
        })
    }

    fn win(&mut self) -> Result<WinDef> {
        self.expect_keyword("by", "win by checkmate")?;
        let cond = self.expect_word("a way to win, like 'checkmate'")?;
        Ok(match cond.node.as_str() {
            "checkmate" => WinDef::Checkmate,
            "no-moves" => WinDef::NoMoves,
            "capturing" => WinDef::Capturing(self.expect_word("a piece name, like 'king'")?),
            "reaching" => {
                let mut squares = vec![self.expect_square("a square, like 'e4'")?];
                while self.peek_word().is_some_and(|w| w != "with") {
                    squares.push(self.expect_square("a square")?);
                }
                self.expect_keyword("with", "win by reaching d4 e4 with king")?;
                let piece = self.expect_word("a piece name, like 'king'")?;
                WinDef::Reaching { squares, piece }
            }
            other => {
                let err = Diagnostic::new(format!("'{other}' isn't a way to win"), cond.span);
                return Err(
                    if crate::diagnostic::did_you_mean(other, WIN_CONDITIONS).is_some() {
                        err.suggest(other, WIN_CONDITIONS)
                    } else {
                        err.with_help(format!("ways to win are: {}", WIN_CONDITIONS.join(", ")))
                    },
                );
            }
        })
    }

    fn draw(&mut self) -> Result<DrawDef> {
        self.expect_keyword("by", "draw by repetition")?;
        let cond = self.expect_word("a kind of draw, like 'repetition'")?;
        Ok(match cond.node.as_str() {
            "stalemate" => DrawDef::Stalemate,
            "repetition" => DrawDef::Repetition,
            "fifty-moves" => DrawDef::FiftyMoves,
            other => {
                let err = Diagnostic::new(format!("'{other}' isn't a kind of draw"), cond.span);
                return Err(
                    if crate::diagnostic::did_you_mean(other, DRAW_CONDITIONS).is_some() {
                        err.suggest(other, DRAW_CONDITIONS)
                    } else {
                        err.with_help(format!("kinds of draw are: {}", DRAW_CONDITIONS.join(", ")))
                    },
                );
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares() {
        assert_eq!(parse_square("a1"), Some((0, 0)));
        assert_eq!(parse_square("e4"), Some((4, 3)));
        assert_eq!(parse_square("p16"), Some((15, 15)));
        assert_eq!(parse_square("q1"), None);
        assert_eq!(parse_square("a0"), None);
        assert_eq!(parse_square("a01"), None);
        assert_eq!(parse_square("a17"), None);
        assert_eq!(parse_square("knight"), None);
    }

    #[test]
    fn parses_a_piece() {
        let file = parse("piece pawn P {\n step forward 2 quiet from rank 2\n}").unwrap();
        let ItemKind::Piece(p) = &file.items[0].kind else {
            panic!("not a piece");
        };
        assert_eq!(p.name.node, "pawn");
        assert_eq!(p.symbol.node, "P");
        let PieceStmt::Move(m) = &p.body[0].node else {
            panic!("not a move");
        };
        assert!(m.quiet.is_some() && m.capture.is_none());
        assert_eq!(m.from_rank.as_ref().map(|r| r.node), Some(2));
        let Shape::Step { dirs, distance } = &m.shape else {
            panic!("not a step");
        };
        assert_eq!(dirs[0].node, Direction::Forward);
        assert_eq!(distance.as_ref().map(|d| d.node), Some(2));
        assert_eq!(p.body[0].span.line, 2);
    }

    #[test]
    fn parses_draws() {
        let file = parse("draw by stalemate draw by repetition draw by fifty-moves").unwrap();
        let draws: Vec<_> = file.items.iter().map(|i| i.kind.clone()).collect();
        assert_eq!(
            draws,
            [DrawDef::Stalemate, DrawDef::Repetition, DrawDef::FiftyMoves].map(ItemKind::Draw)
        );
        let source = "draw by repetitoin";
        let err = parse(source).unwrap_err();
        assert!(err.render(source, "x").contains("repetition"), "{err:?}");
    }
}
