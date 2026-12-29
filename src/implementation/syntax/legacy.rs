use super::*;

pub(super) fn parse_legacy_value(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Expression, Diagnostic> {
    let source = source.trim();
    if level >= Level::Three {
        let items = split_list_items(source);
        if items.len() > 1 {
            return Ok(Expression::Literal(Value::List(
                items
                    .into_iter()
                    .map(|item| {
                        parse_legacy_value(item, level, vocabulary, span).and_then(|expression| {
                            match expression {
                                Expression::Literal(value) => Ok(value),
                                Expression::Name(name) => Ok(Value::Text(name)),
                                _ => Err(Diagnostic {
                                    span,
                                    message: "list items must be values at this Hedy level"
                                        .to_owned(),
                                }),
                            }
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            )));
        }
    }
    if source == "" {
        return Err(Diagnostic {
            span,
            message: "assignment requires a value".to_owned(),
        });
    }
    let has_operator = source
        .chars()
        .any(|character| matches!(character, '+' | '-' | '*' | '/'))
        || source.contains(" at ")
        || source.starts_with('(')
        || source.starts_with('"')
        || source.starts_with('\'');
    if source.parse::<f64>().is_ok() || has_operator {
        return parse_expression(source, level, vocabulary, span);
    }
    if source.starts_with('"') || source.starts_with('\'') {
        return parse_expression(source, level, vocabulary, span);
    }
    if valid_identifier(source) {
        return Ok(Expression::Name(source.to_owned()));
    }
    Ok(Expression::Literal(Value::Text(source.to_owned())))
}

pub(super) fn parse_statement(
    line: &str,
    span: Span,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Statement, Diagnostic> {
    if let Some(statement) = parse_output_input_statement(line, span, level, vocabulary)? {
        return Ok(statement);
    }
    if let Some(statement) = parse_host_statement(line, span, level, vocabulary)? {
        return Ok(statement);
    }
    if let Some(statement) = parse_assignment_statement(line, span, level, vocabulary)? {
        return Ok(statement);
    }
    if let Some(statement) = parse_list_mutation_statement(line, span, level, vocabulary)? {
        return Ok(statement);
    }
    Err(Diagnostic {
        span,
        message: format!("unsupported syntax at Hedy level {}", level.number()),
    })
}

fn parse_output_input_statement(
    line: &str,
    span: Span,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Option<Statement>, Diagnostic> {
    let invalid = |message: String| Diagnostic { span, message };

    if let Some(rest) = command_tail(line, &vocabulary.echo) {
        if level != Level::One {
            return Err(invalid("echo is available only at Hedy level 1".to_owned()));
        }
        return Ok(Some(Statement {
            span,
            kind: StatementKind::Echo(rest.to_owned()),
        }));
    }

    if let Some(rest) = command_tail(line, &vocabulary.print) {
        if rest.is_empty() {
            return Err(invalid("print requires text".to_owned()));
        }
        return Ok(Some(Statement {
            span,
            kind: StatementKind::Print(parse_parts(rest, level, vocabulary, span)?),
        }));
    }

    if let Some(rest) = command_tail(line, &vocabulary.ask) {
        if level != Level::One {
            return Err(invalid(format!(
                "at Hedy level {}, store input in a variable with `{}`",
                level.number(),
                vocabulary.is
            )));
        }
        if rest.is_empty() {
            return Err(invalid("ask requires a question".to_owned()));
        }
        return Ok(Some(Statement {
            span,
            kind: StatementKind::Ask {
                target: None,
                prompt: parse_parts(rest, level, vocabulary, span)?,
            },
        }));
    }

    Ok(None)
}

fn parse_host_statement(
    line: &str,
    span: Span,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Option<Statement>, Diagnostic> {
    let invalid = |message: String| Diagnostic { span, message };

    if let Some(rest) = command_tail(line, &vocabulary.forward) {
        let kind = if rest.is_empty() {
            StatementKind::Forward(50.0)
        } else if level >= Level::Seven {
            StatementKind::ForwardExpression(parse_expression(rest, level, vocabulary, span)?)
        } else if rest.parse::<f64>().is_ok() {
            StatementKind::Forward(parse_finite_number(rest, "forward", span)?)
        } else {
            StatementKind::ForwardExpression(parse_legacy_value(rest, level, vocabulary, span)?)
        };
        return Ok(Some(Statement { span, kind }));
    }

    if let Some(rest) = command_tail(line, &vocabulary.turn) {
        let kind = if level == Level::One {
            match rest {
                value if value == vocabulary.left => StatementKind::Turn(Turn::Left),
                value if value == vocabulary.right || value.is_empty() => {
                    StatementKind::Turn(Turn::Right)
                }
                _ => {
                    return Err(invalid(
                        "level 1 turn accepts `left`, `right`, or no argument".to_owned(),
                    ));
                }
            }
        } else if rest == vocabulary.left {
            StatementKind::Turn(Turn::Left)
        } else if rest == vocabulary.right || rest.is_empty() {
            StatementKind::Turn(Turn::Right)
        } else if level >= Level::Seven {
            StatementKind::TurnExpression(parse_expression(rest, level, vocabulary, span)?)
        } else if rest.parse::<f64>().is_ok() {
            StatementKind::Turn(Turn::Degrees(parse_finite_number(rest, "turn", span)?))
        } else {
            StatementKind::TurnExpression(parse_legacy_value(rest, level, vocabulary, span)?)
        };
        return Ok(Some(Statement { span, kind }));
    }

    if let Some(rest) = command_tail(line, &vocabulary.play) {
        if rest.is_empty() {
            return Err(invalid("play requires a note".to_owned()));
        }
        let kind = if valid_note(rest) {
            StatementKind::Play(rest.to_owned())
        } else if level >= Level::Seven {
            StatementKind::PlayExpression(parse_expression(rest, level, vocabulary, span)?)
        } else {
            return Err(invalid("play requires a musical note".to_owned()));
        };
        return Ok(Some(Statement { span, kind }));
    }

    if let Some(rest) = command_tail(line, &vocabulary.sleep) {
        if level < Level::Two {
            return Err(invalid("sleep is introduced at Hedy level 2".to_owned()));
        }
        let kind = if rest.is_empty() {
            StatementKind::Sleep(1.0)
        } else if level >= Level::Seven {
            StatementKind::SleepExpression(parse_expression(rest, level, vocabulary, span)?)
        } else if rest.parse::<f64>().is_ok() {
            let seconds = parse_finite_number(rest, "sleep", span)?;
            if seconds < 0.0 {
                return Err(invalid("sleep duration cannot be negative".to_owned()));
            }
            StatementKind::Sleep(seconds)
        } else {
            StatementKind::SleepExpression(parse_legacy_value(rest, level, vocabulary, span)?)
        };
        return Ok(Some(Statement { span, kind }));
    }

    if let Some(rest) = command_tail(line, &vocabulary.clear) {
        if level < Level::Four {
            return Err(invalid("clear is introduced at Hedy level 4".to_owned()));
        }
        if !rest.is_empty() {
            return Err(invalid("clear does not take arguments".to_owned()));
        }
        return Ok(Some(Statement {
            span,
            kind: StatementKind::Clear,
        }));
    }

    if let Some(rest) = command_tail(line, &vocabulary.color) {
        if level < Level::Four {
            return Err(invalid("color is introduced at Hedy level 4".to_owned()));
        }
        if rest.is_empty() {
            return Err(invalid("color requires a color name".to_owned()));
        }
        let kind = if is_turtle_color(rest) {
            StatementKind::Color(vec![Part::Literal(rest.to_owned())])
        } else if level >= Level::Seven {
            StatementKind::ColorExpression(parse_expression(rest, level, vocabulary, span)?)
        } else {
            StatementKind::Color(parse_parts(rest, level, vocabulary, span)?)
        };
        return Ok(Some(Statement { span, kind }));
    }

    Ok(None)
}

fn parse_assignment_statement(
    line: &str,
    span: Span,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Option<Statement>, Diagnostic> {
    let invalid = |message: String| Diagnostic { span, message };

    if level >= Level::Two {
        if let Some((name, right)) = split_assignment(line, &vocabulary.is) {
            if !valid_identifier(name) {
                return Err(invalid(format!("invalid variable name `{name}`")));
            }
            if right.is_empty() {
                return Err(invalid("assignment requires a value".to_owned()));
            }
            if let Some(prompt) = command_tail(right, &vocabulary.ask) {
                if prompt.is_empty() {
                    return Err(invalid("ask requires a question".to_owned()));
                }
                return Ok(Some(Statement {
                    span,
                    kind: StatementKind::Ask {
                        target: Some(name.to_owned()),
                        prompt: parse_parts(prompt, level, vocabulary, span)?,
                    },
                }));
            }

            let value = if level >= Level::Three {
                let items = split_list_items(right);
                if items.len() > 1 {
                    Assignment::List(
                        items
                            .into_iter()
                            .map(|item| parse_parts(item, level, vocabulary, span))
                            .collect::<Result<Vec<_>, _>>()?,
                    )
                } else {
                    Assignment::Parts(parse_parts(right, level, vocabulary, span)?)
                }
            } else {
                Assignment::Parts(parse_parts(right, level, vocabulary, span)?)
            };

            return Ok(Some(Statement {
                span,
                kind: StatementKind::Assign {
                    name: name.to_owned(),
                    value,
                },
            }));
        }
    }

    Ok(None)
}

fn parse_list_mutation_statement(
    line: &str,
    span: Span,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Option<Statement>, Diagnostic> {
    let invalid = |message: String| Diagnostic { span, message };

    if (Level::Three..Level::Thirteen).contains(&level) {
        if let Some((item, list)) = split_two_word_command(line, &vocabulary.add, &vocabulary.to) {
            if !valid_identifier(list) || item.is_empty() {
                return Err(invalid("add syntax is `add item to list`".to_owned()));
            }
            return Ok(Some(Statement {
                span,
                kind: StatementKind::AddTo {
                    item: parse_parts(item, level, vocabulary, span)?,
                    list: list.to_owned(),
                },
            }));
        }
        if let Some((item, list)) =
            split_two_word_command(line, &vocabulary.remove, &vocabulary.from)
        {
            if !valid_identifier(list) || item.is_empty() {
                return Err(invalid(
                    "remove syntax is `remove item from list`".to_owned(),
                ));
            }
            return Ok(Some(Statement {
                span,
                kind: StatementKind::RemoveFrom {
                    item: parse_parts(item, level, vocabulary, span)?,
                    list: list.to_owned(),
                },
            }));
        }
    }

    Ok(None)
}

pub(super) fn command_tail<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    if rest.is_empty() {
        Some("")
    } else if rest.starts_with(char::is_whitespace) {
        Some(rest.trim())
    } else {
        None
    }
}

pub(super) fn split_assignment<'a>(line: &'a str, keyword: &str) -> Option<(&'a str, &'a str)> {
    let separator = format!(" {keyword} ");
    let (name, right) = line.split_once(&separator)?;
    Some((name.trim(), right.trim()))
}

pub(super) fn split_two_word_command<'a>(
    line: &'a str,
    first: &str,
    second: &str,
) -> Option<(&'a str, &'a str)> {
    let prefix = format!("{first} ");
    let rest = line.strip_prefix(&prefix)?;
    let separator = format!(" {second} ");
    let (item, list) = rest.rsplit_once(&separator)?;
    Some((item.trim(), list.trim()))
}

pub(super) fn split_list_items(source: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut start = 0;
    let mut quote = None;
    for (index, character) in source.char_indices() {
        match quote {
            Some(active) if is_quote_close(active, character) => quote = None,
            None if is_quote_open(character) => quote = Some(character),
            None if is_comma(character) => {
                items.push(source[start..index].trim());
                start = index + character.len_utf8();
            }
            _ => {}
        }
    }
    items.push(source[start..].trim());
    items
}

pub(super) fn parse_parts(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Vec<Part>, Diagnostic> {
    if level < Level::Four {
        return Ok(vec![Part::Template(source.to_owned())]);
    }

    let mut parts = Vec::new();
    let mut cursor = 0;
    while cursor < source.len() {
        let character = source[cursor..]
            .chars()
            .next()
            .expect("cursor is in bounds");
        if character.is_whitespace() || is_comma(character) {
            cursor += character.len_utf8();
            continue;
        }

        if is_quote_open(character) {
            let quote = character;
            let start = cursor + quote.len_utf8();
            let Some((end, close_length)) = find_quote_close(source, start, quote) else {
                return Err(Diagnostic {
                    span,
                    message: "unterminated quoted text".to_owned(),
                });
            };
            parts.push(Part::Literal(unescape_string(&source[start..end])));
            cursor = end + close_length;
            continue;
        }

        let start = cursor;
        while cursor < source.len() {
            let character = source[cursor..]
                .chars()
                .next()
                .expect("cursor is in bounds");
            if character.is_whitespace() || is_comma(character) {
                break;
            }
            cursor += character.len_utf8();
        }
        let word = &source[start..cursor];
        if word == vocabulary.answer {
            parts.push(Part::Answer);
            continue;
        }
        if !valid_identifier(word) {
            return Err(Diagnostic {
                span,
                message: format!("text `{word}` must be quoted at Hedy level 4"),
            });
        }

        let after_word = skip_separators(source, cursor);
        if let Some((at, after_at)) = read_word(source, after_word) {
            let after_at = skip_separators(source, after_at);
            if at == vocabulary.at {
                if let Some((random, after_random)) = read_word(source, after_at) {
                    if random == vocabulary.random {
                        parts.push(Part::RandomList(word.to_owned()));
                        cursor = after_random;
                        continue;
                    }
                }
            }
        }
        parts.push(Part::Variable(word.to_owned()));
    }

    if parts.is_empty() {
        return Err(Diagnostic {
            span,
            message: "text expression is empty".to_owned(),
        });
    }
    Ok(parts)
}

pub(super) fn parse_finite_number(
    source: &str,
    command: &str,
    span: Span,
) -> Result<f64, Diagnostic> {
    let value = source.parse::<f64>().map_err(|_| Diagnostic {
        span,
        message: format!("{command} requires a numeric literal"),
    })?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Diagnostic {
            span,
            message: format!("{command} requires a finite number"),
        })
    }
}

pub(super) fn valid_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    matches!(characters.next(), Some(character) if character.is_alphabetic() || character == '_')
        && characters.all(|character| character.is_alphanumeric() || character == '_')
}

pub(super) fn valid_note(note: &str) -> bool {
    let bytes = note.as_bytes();
    matches!(bytes.first(), Some(b'A'..=b'G'))
        && (bytes.len() == 1
            || (bytes.len() == 2 && bytes[1].is_ascii_digit())
            || (bytes.len() == 3 && matches!(bytes[1], b'#' | b'b') && bytes[2].is_ascii_digit()))
}

pub(super) fn is_turtle_color(color: &str) -> bool {
    matches!(
        color,
        "black"
            | "blue"
            | "brown"
            | "gray"
            | "green"
            | "orange"
            | "pink"
            | "purple"
            | "red"
            | "white"
            | "yellow"
    )
}
