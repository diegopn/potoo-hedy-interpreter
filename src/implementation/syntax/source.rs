pub(super) fn is_quote_open(character: char) -> bool {
    matches!(
        character,
        '\'' | '"' | '‘' | '“' | '„' | '”' | '«' | '《' | '「'
    )
}

pub(super) fn is_quote_close(open: char, close: char) -> bool {
    match open {
        '\'' | '"' | '”' => open == close,
        '‘' => close == '’',
        '“' => close == '”',
        '„' => matches!(close, '“' | '”'),
        '«' => close == '»',
        '《' => close == '》',
        '「' => close == '」',
        _ => false,
    }
}

pub(super) fn find_quote_close(source: &str, start: usize, open: char) -> Option<(usize, usize)> {
    let mut escaped = false;
    for (offset, character) in source[start..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if is_quote_close(open, character) {
            return Some((start + offset, character.len_utf8()));
        }
    }
    None
}

pub(super) fn is_comma(character: char) -> bool {
    matches!(character, ',' | '،' | '，' | '、')
}

pub(super) fn trim_source_line(source: &str) -> &str {
    let bytes = source.as_bytes();
    let has_ascii_whitespace_at_edge = bytes.first().is_some_and(|byte| byte.is_ascii_whitespace())
        || bytes.last().is_some_and(|byte| byte.is_ascii_whitespace());

    if has_ascii_whitespace_at_edge {
        source.trim_ascii().trim()
    } else {
        source.trim()
    }
}

pub(super) fn strip_comment(line: &str) -> &str {
    if !line.contains('#') {
        return line;
    }

    let mut quote = None;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' && quote.is_some() {
            escaped = true;
            continue;
        }
        match quote {
            Some(active) if is_quote_close(active, character) => quote = None,
            None if is_quote_open(character) => quote = Some(character),
            None if character == '#' => return &line[..index],
            _ => {}
        }
    }
    line
}

pub(super) fn unescape_string(value: &str) -> String {
    let mut result = String::new();
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            match characters.next() {
                Some('n') => result.push('\n'),
                Some('r') => result.push('\r'),
                Some('t') => result.push('\t'),
                Some(escaped) => result.push(escaped),
                None => result.push('\\'),
            }
        } else {
            result.push(character);
        }
    }
    result
}

pub(in crate::implementation) fn skip_separators(source: &str, mut cursor: usize) -> usize {
    while cursor < source.len() {
        let character = source[cursor..]
            .chars()
            .next()
            .expect("cursor is in bounds");
        if character.is_whitespace() || is_comma(character) {
            cursor += character.len_utf8();
        } else {
            break;
        }
    }
    cursor
}

pub(in crate::implementation) fn read_word(source: &str, cursor: usize) -> Option<(&str, usize)> {
    if cursor >= source.len() {
        return None;
    }
    let rest = &source[cursor..];
    let end = rest
        .char_indices()
        .find_map(|(index, character)| {
            if character.is_whitespace() || is_comma(character) {
                Some(index)
            } else {
                None
            }
        })
        .unwrap_or(rest.len());
    if end == 0 {
        None
    } else {
        Some((&rest[..end], cursor + end))
    }
}
