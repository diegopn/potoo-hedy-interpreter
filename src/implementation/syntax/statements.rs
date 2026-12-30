use super::*;

pub(super) fn split_inline_if<'a>(
    source: &'a str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Option<(&'a str, &'a str, Option<&'a str>)> {
    let (before_else, else_body) = split_once_outside_quotes(source, " else ")
        .map_or((source, None), |(before, after)| {
            (before, Some(after.trim()))
        });
    for (index, character) in before_else.char_indices() {
        if !character.is_whitespace() {
            continue;
        }
        let condition = before_else[..index].trim();
        let command = before_else[index..].trim();
        if condition.is_empty() || command.is_empty() {
            continue;
        }
        if parse_condition(condition, level, vocabulary, span).is_err() {
            continue;
        }
        if begins_command(command, &vocabulary.repeat) && level == Level::Eight {
            return Some((condition, command, else_body));
        }
        if parse_advanced_statement(
            &SourceLine {
                text: command.to_owned(),
                indent: 0,
                span,
            },
            level,
            vocabulary,
        )
        .is_ok()
        {
            return Some((condition, command, else_body));
        }
    }
    None
}

pub(super) fn split_once_outside_quotes<'a>(
    source: &'a str,
    delimiter: &str,
) -> Option<(&'a str, &'a str)> {
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in source.char_indices() {
        if quote.is_none() && source[index..].starts_with(delimiter) {
            return Some((&source[..index], &source[index + delimiter.len()..]));
        }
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
            _ => {}
        }
    }
    None
}

pub(super) fn take_simple_body(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    inline: Option<&str>,
    span: Span,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Vec<Statement>, Diagnostic> {
    if let Some(text) = inline {
        return Ok(vec![parse_inline_simple(
            text,
            span,
            indent,
            level,
            vocabulary,
            nesting,
            diagnostics,
        )?]);
    }
    let line = lines
        .get(*cursor)
        .filter(|line| line.indent == indent && !is_clause_line(&line.text, vocabulary))
        .ok_or_else(|| Diagnostic {
            span,
            message: "expected one command after the conditional".to_owned(),
        })?
        .clone();
    *cursor += 1;
    Ok(vec![parse_inline_simple(
        &line.text,
        line.span,
        line.indent,
        level,
        vocabulary,
        nesting,
        diagnostics,
    )?])
}

pub(super) fn parse_inline_simple(
    text: &str,
    span: Span,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Statement, Diagnostic> {
    if begins_command(text, &vocabulary.repeat) {
        let lines = [SourceLine {
            text: text.to_owned(),
            indent,
            span,
        }];
        let mut cursor = 0;
        parse_repeat_block(
            &lines,
            &mut cursor,
            indent,
            level,
            vocabulary,
            nesting,
            diagnostics,
        )
    } else {
        parse_advanced_statement(
            &SourceLine {
                text: text.to_owned(),
                indent,
                span,
            },
            level,
            vocabulary,
        )
    }
}

pub(super) fn split_assignment_operator<'a>(
    line: &'a str,
    level: Level,
    vocabulary: &Vocabulary,
) -> Option<(&'a str, &'a str)> {
    if level >= Level::Seven {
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
                Some(active) if is_quote_close(active, character) => {
                    quote = None;
                    continue;
                }
                Some(_) => continue,
                None if is_quote_open(character) => {
                    quote = Some(character);
                    continue;
                }
                _ => {}
            }
            if character == '='
                && line.as_bytes().get(index.wrapping_sub(1)) != Some(&b'=')
                && line.as_bytes().get(index + 1) != Some(&b'=')
            {
                let left = line[..index].trim();
                let right = line[index + 1..].trim();
                if !left.is_empty() && !right.is_empty() {
                    return Some((left, right));
                }
            }
        }
        let delimiter = format!(" {} ", vocabulary.is);
        if let Some((left, right)) = split_once_outside_quotes(line, &delimiter) {
            if !left.trim().is_empty() && !right.trim().is_empty() {
                return Some((left.trim(), right.trim()));
            }
        }
        return None;
    }
    let delimiter = format!(" {} ", vocabulary.is);
    let (left, right) = split_once_outside_quotes(line, &delimiter)?;
    Some((left.trim(), right.trim()))
}

pub(super) fn call_arguments<'a>(line: &'a str, command: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(command)?.trim_start();
    let rest = rest.strip_prefix('(')?;
    let close = rest.rfind(')')?;
    if !rest[close + 1..].trim().is_empty() {
        return None;
    }
    Some(&rest[..close])
}

pub(super) fn parse_print_arguments(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Vec<Expression>, Diagnostic> {
    if source.trim().is_empty() {
        return Err(Diagnostic {
            span,
            message: "print requires an expression".to_owned(),
        });
    }
    let arguments = split_top_level(source, ',');
    if arguments.len() > 1 {
        if arguments[..arguments.len() - 1]
            .iter()
            .any(|argument| argument.trim().is_empty())
        {
            return Err(Diagnostic {
                span,
                message: "missing print argument".to_owned(),
            });
        }
        return arguments
            .into_iter()
            .filter(|argument| !argument.trim().is_empty())
            .map(|argument| parse_output_expression(argument.trim(), level, vocabulary, span))
            .collect();
    }
    Ok(vec![parse_output_expression(
        source.trim(),
        level,
        vocabulary,
        span,
    )?])
}

pub(super) fn parse_legacy_print(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Vec<Expression>, Diagnostic> {
    let arguments = split_top_level(source, ',');
    if arguments.len() > 1 {
        return arguments
            .into_iter()
            .filter(|argument| !argument.trim().is_empty())
            .map(|argument| parse_output_expression(argument.trim(), level, vocabulary, span))
            .collect();
    }
    match parse_expression(source.trim(), level, vocabulary, span) {
        Ok(expression) => Ok(vec![expression]),
        Err(_) => parse_interpolated_expressions(source, level, vocabulary, span),
    }
}

pub(super) fn parse_output_expression(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Expression, Diagnostic> {
    match parse_expression(source, level, vocabulary, span) {
        Ok(expression) => Ok(expression),
        Err(_) => parse_interpolated_expressions(source, level, vocabulary, span)
            .map(Expression::Concatenate),
    }
}

pub(super) fn parse_interpolated_expressions(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Vec<Expression>, Diagnostic> {
    let mut parts = Vec::new();
    let mut cursor = 0;
    while cursor < source.len() {
        while cursor < source.len() {
            let character = source[cursor..]
                .chars()
                .next()
                .expect("cursor is in bounds");
            if !character.is_whitespace() {
                break;
            }
            cursor += character.len_utf8();
        }
        if cursor == source.len() {
            break;
        }
        let character = source[cursor..]
            .chars()
            .next()
            .expect("cursor is in bounds");
        if is_quote_open(character) {
            let quote = character;
            let start = cursor + quote.len_utf8();
            let (close, close_length) =
                find_quote_close(source, start, quote).ok_or_else(|| Diagnostic {
                    span,
                    message: "unterminated quoted text".to_owned(),
                })?;
            let text = unescape_string(&source[start..close]);
            parts.push(Expression::Literal(Value::Text(text)));
            cursor = close + close_length;
        } else {
            let start = cursor;
            let mut quote = None;
            let mut depth = 0usize;
            let mut escaped = false;
            let mut end = source.len();
            for (offset, current) in source[cursor..].char_indices() {
                if escaped {
                    escaped = false;
                    continue;
                }
                if current == '\\' && quote.is_some() {
                    escaped = true;
                    continue;
                }
                match quote {
                    Some(active) if is_quote_close(active, current) => quote = None,
                    None if is_quote_open(current) && depth == 0 => {
                        end = cursor + offset;
                        break;
                    }
                    None if is_quote_open(current) => quote = Some(current),
                    None if matches!(current, '(' | '[') => depth += 1,
                    None if matches!(current, ')' | ']') => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
            let expression_text = source[start..end].trim();
            if expression_text.is_empty() {
                return Err(Diagnostic {
                    span,
                    message: "expected an expression after quoted text".to_owned(),
                });
            }
            parts.push(parse_expression(expression_text, level, vocabulary, span)?);
            cursor = end;
        }
    }
    Ok(parts)
}

pub(super) fn split_top_level(source: &str, separator: char) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in source.char_indices() {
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
            None if matches!(character, '(' | '[') => depth += 1,
            None if matches!(character, ')' | ']') => depth = depth.saturating_sub(1),
            None if (character == separator || (separator == ',' && is_comma(character)))
                && depth == 0 =>
            {
                pieces.push(&source[start..index]);
                start = index + character.len_utf8();
            }
            _ => {}
        }
    }
    pieces.push(&source[start..]);
    pieces
}
