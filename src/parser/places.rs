use crate::common_types::{Token, TokenKind};

pub(super) fn path(tokens: &[Token], start: usize, end: usize) -> Option<(String, usize)> {
    let first = tokens.get(start)?;
    if start >= end || !matches!(first.kind, TokenKind::Identifier | TokenKind::KeywordMy) {
        return None;
    }
    let mut name = first.lexeme.clone();
    let mut cursor = start + 1;
    while cursor + 1 < end
        && tokens[cursor].lexeme == "."
        && tokens[cursor + 1].kind == TokenKind::Identifier
    {
        name.push('.');
        name.push_str(&tokens[cursor + 1].lexeme);
        cursor += 2;
    }
    Some((name, cursor))
}
