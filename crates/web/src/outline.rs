//! A rules file as a plain outline for the visual builder: one entry per line of the file,
//! as JSON. `web/src/outline.ts` turns the outline back into text, so the builder and text
//! can be edited in turn without losing anything but end-of-line comments.
//!
//! Only the syntax is read, not the meaning, so a file that parses but has mistakes,
//! like a piece name used before it's defined, still opens in the builder for the user to fix.

use tempo::ast::*;
use tempo::diagnostic::Diagnostic;
use tempo::parser::parse;

use crate::json::Json;

/// The outline of a rules file, or the syntax error that stops it from being read.
pub fn outline(source: &str) -> Result<String, Diagnostic> {
    let file = parse(source)?;
    // Lines that are only a comment, with their line number and text after the `#`.
    let mut comments: Vec<(u32, String)> = source
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let text = line.trim_start().strip_prefix('#')?;
            Some((
                i as u32 + 1,
                text.strip_prefix(' ').unwrap_or(text).to_string(),
            ))
        })
        .collect();
    comments.reverse();
    // Moves the comments above `line` into `out`.
    let take = |comments: &mut Vec<(u32, String)>, line: u32, out: &mut Vec<Json>| {
        while comments.last().is_some_and(|c| c.0 < line) {
            let (_, text) = comments.pop().unwrap();
            out.push(Json::object([
                ("kind", "comment".into()),
                ("text", text.into()),
            ]));
        }
    };

    let mut items = Vec::new();
    for item in &file.items {
        take(&mut comments, item.span.line, &mut items);
        items.push(match &item.kind {
            ItemKind::Game(name) => {
                Json::object([("kind", "game".into()), ("name", name.node.as_str().into())])
            }
            ItemKind::Board { width, height } => Json::object([
                ("kind", "board".into()),
                ("width", number(width)),
                ("height", number(height)),
            ]),
            ItemKind::Piece(p) => {
                let mut body = Vec::new();
                for stmt in &p.body {
                    take(&mut comments, stmt.span.line, &mut body);
                    body.push(statement(&stmt.node));
                }
                Json::object([
                    ("kind", "piece".into()),
                    ("name", p.name.node.as_str().into()),
                    ("symbol", p.symbol.node.as_str().into()),
                    ("body", Json::List(body)),
                ])
            }
            ItemKind::Setup(text) => Json::object([
                ("kind", "setup".into()),
                ("text", text.node.as_str().into()),
            ]),
            ItemKind::Castle(c) => Json::object([
                ("kind", "castle".into()),
                ("name", c.name.node.as_str().into()),
                ("kingFrom", square(&c.king_from)),
                ("kingTo", square(&c.king_to)),
                ("rookFrom", square(&c.rook_from)),
                ("rookTo", square(&c.rook_to)),
            ]),
            ItemKind::Rule(RuleDef::EnPassant) => rule("en-passant"),
            ItemKind::Rule(RuleDef::ForcedCaptures) => rule("forced-captures"),
            ItemKind::Rule(RuleDef::Explosions { radius, spare }) => Json::object([
                ("kind", "explosions".into()),
                ("radius", radius.as_ref().map_or(Json::Null, number)),
                ("spare", words(spare)),
            ]),
            ItemKind::Win(WinDef::Checkmate) => win("checkmate"),
            ItemKind::Win(WinDef::NoMoves) => win("no-moves"),
            ItemKind::Win(WinDef::Capturing(piece)) => Json::object([
                ("kind", "winCapturing".into()),
                ("piece", piece.node.as_str().into()),
            ]),
            ItemKind::Win(WinDef::Reaching { squares, piece }) => Json::object([
                ("kind", "winReaching".into()),
                ("squares", Json::list(squares.iter().map(square))),
                ("piece", piece.node.as_str().into()),
            ]),
            ItemKind::Draw(d) => {
                let by = match d {
                    DrawDef::Stalemate => "stalemate",
                    DrawDef::Repetition => "repetition",
                    DrawDef::FiftyMoves => "fifty-moves",
                };
                Json::object([("kind", "draw".into()), ("by", by.into())])
            }
        });
    }
    take(&mut comments, u32::MAX, &mut items);
    Ok(Json::List(items).to_string())
}

fn statement(stmt: &PieceStmt) -> Json {
    match stmt {
        PieceStmt::Royal => Json::object([("kind", "royal".into())]),
        PieceStmt::Promote { rank, to } => Json::object([
            ("kind", "promote".into()),
            ("rank", number(rank)),
            ("to", words(to)),
        ]),
        PieceStmt::Move(m) => {
            let dirs = |dirs: &[Spanned<Direction>]| {
                Json::list(dirs.iter().map(|d| {
                    let i = Direction::NAMES
                        .iter()
                        .position(|&n| Direction::from_name(n) == Some(d.node))
                        .expect("every direction has a name");
                    Direction::NAMES[i].into()
                }))
            };
            let maybe = |n: &Option<Spanned<u32>>| n.as_ref().map_or(Json::Null, number);
            let (kind, shape) = match &m.shape {
                Shape::Step { dirs: d, distance } => {
                    ("step", [("dirs", dirs(d)), ("distance", maybe(distance))])
                }
                Shape::Slide { dirs: d, limit } => {
                    ("slide", [("dirs", dirs(d)), ("limit", maybe(limit))])
                }
                Shape::Leap { dx, dy } => ("leap", [("dx", number(dx)), ("dy", number(dy))]),
            };
            let mode = match (m.quiet, m.capture) {
                (Some(_), _) => "quiet",
                (None, Some(_)) => "capture",
                (None, None) => "",
            };
            let [a, b] = shape;
            Json::object([
                ("kind", kind.into()),
                a,
                b,
                ("mode", mode.into()),
                ("fromRank", maybe(&m.from_rank)),
            ])
        }
    }
}

fn number(n: &Spanned<u32>) -> Json {
    (n.node as usize).into()
}

fn square(s: &Spanned<Square>) -> Json {
    let (file, rank) = s.node;
    format!("{}{}", (b'a' + file) as char, rank + 1).into()
}

fn words(list: &[Spanned<String>]) -> Json {
    Json::list(list.iter().map(|w| w.node.as_str().into()))
}

fn rule(name: &str) -> Json {
    Json::object([("kind", "rule".into()), ("rule", name.into())])
}

fn win(by: &str) -> Json {
    Json::object([("kind", "win".into()), ("by", by.into())])
}
