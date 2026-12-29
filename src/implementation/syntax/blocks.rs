use super::*;

pub(super) fn parse_block(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Statement> {
    const MAX_BLOCK_DEPTH: usize = 16;
    if nesting >= MAX_BLOCK_DEPTH {
        if let Some(line) = lines.get(*cursor) {
            diagnostics.push(Diagnostic {
                span: line.span,
                message: "block nesting limit exceeded".to_owned(),
            });
        }
        *cursor = lines.len();
        return Vec::new();
    }
    let mut statements = Vec::new();
    while *cursor < lines.len() {
        let line = &lines[*cursor];
        if line.indent < indent {
            break;
        }
        if line.indent > indent {
            diagnostics.push(Diagnostic {
                span: line.span,
                message: "unexpected indentation".to_owned(),
            });
            *cursor += 1;
            continue;
        }
        if is_clause_line(&line.text, vocabulary) {
            break;
        }

        let statement = if begins_command(&line.text, &vocabulary.if_word) {
            parse_if_block(
                lines,
                cursor,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
            )
        } else if begins_command(&line.text, &vocabulary.repeat) {
            parse_repeat_block(
                lines,
                cursor,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
            )
        } else if begins_command(&line.text, &vocabulary.for_word) {
            parse_for_block(
                lines,
                cursor,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
            )
        } else if begins_command(&line.text, &vocabulary.while_word) {
            parse_while_block(
                lines,
                cursor,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
            )
        } else if begins_command(&line.text, &vocabulary.define)
            || begins_command(&line.text, "def")
        {
            parse_define_block(
                lines,
                cursor,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
            )
        } else {
            let source_line = line.clone();
            *cursor += 1;
            parse_advanced_statement(&source_line, level, vocabulary)
        };

        match statement {
            Ok(statement) => statements.push(statement),
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }
    statements
}

pub(super) fn parse_advanced_statement(
    line: &SourceLine,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Statement, Diagnostic> {
    let text = &line.text;
    let span = line.span;
    let invalid = |message: String| Diagnostic { span, message };

    if text == &vocabulary.return_word || text.starts_with(&format!("{} ", vocabulary.return_word))
    {
        if level < Level::Fifteen {
            return Err(invalid("return is introduced at Hedy level 15".to_owned()));
        }
        let value = text[vocabulary.return_word.len()..].trim();
        return Ok(Statement {
            span,
            kind: StatementKind::Return(if value.is_empty() {
                None
            } else {
                Some(parse_expression(value, level, vocabulary, span)?)
            }),
        });
    }

    if begins_command(text, &vocabulary.call) {
        if level != Level::Twelve {
            return Err(invalid(
                "define/call syntax is available only at Hedy level 12".to_owned(),
            ));
        }
        let rest = text[vocabulary.call.len()..].trim();
        let delimiter = format!(" {} ", vocabulary.with);
        if rest.contains(&delimiter) {
            return Err(invalid(
                "level 12 functions do not take arguments; arguments are introduced at level 15"
                    .to_owned(),
            ));
        }
        if !valid_identifier(rest) {
            return Err(invalid("call requires a function name".to_owned()));
        }
        return Ok(Statement {
            span,
            kind: StatementKind::Call {
                name: rest.to_owned(),
                arguments: Vec::new(),
            },
        });
    }

    if level >= Level::Thirteen {
        if let Some(arguments) = call_arguments(text, &vocabulary.print) {
            let expressions = parse_print_arguments(arguments, level, vocabulary, span)?;
            if expressions.is_empty() {
                return Err(invalid("print requires an expression".to_owned()));
            }
            return Ok(Statement {
                span,
                kind: StatementKind::PrintExpressions(expressions),
            });
        }
        if begins_command(text, &vocabulary.print) {
            return Err(invalid(
                "Python-style print calls require parentheses from Hedy level 13".to_owned(),
            ));
        }
    }

    if let Some(rest) = command_tail(text, &vocabulary.echo) {
        if level != Level::One {
            return Err(invalid("echo is available only at Hedy level 1".to_owned()));
        }
        return Ok(Statement {
            span,
            kind: StatementKind::Echo(rest.to_owned()),
        });
    }

    if level >= Level::Seven && level < Level::Thirteen {
        if let Some(rest) = command_tail(text, &vocabulary.print) {
            return Ok(Statement {
                span,
                kind: StatementKind::PrintExpressions(parse_legacy_print(
                    rest, level, vocabulary, span,
                )?),
            });
        }
    }

    if level >= Level::Seven {
        if let Some((name, right)) = split_assignment_operator(text, level, vocabulary) {
            if !valid_identifier(name) {
                return Err(invalid(format!("invalid variable name `{name}`")));
            }
            if level >= Level::Thirteen && command_tail(right, &vocabulary.ask).is_some() {
                return Err(invalid(
                    "the `ask` assignment form is unavailable from Hedy level 13; use `input(...)`"
                        .to_owned(),
                ));
            }
            if let Some(prompt) = command_tail(right, &vocabulary.ask) {
                if prompt.is_empty() {
                    return Err(invalid("ask requires a question".to_owned()));
                }
                return Ok(Statement {
                    span,
                    kind: StatementKind::Ask {
                        target: Some(name.to_owned()),
                        prompt: parse_parts(prompt, level, vocabulary, span)?,
                    },
                });
            }
            let expression = if level >= Level::Thirteen {
                parse_expression(right, level, vocabulary, span)?
            } else {
                parse_legacy_value(right, level, vocabulary, span)?
            };
            return Ok(Statement {
                span,
                kind: StatementKind::AssignExpression {
                    name: name.to_owned(),
                    expression,
                },
            });
        }
    }

    if level >= Level::Fifteen {
        if let Some(open) = text.find('(') {
            if text.ends_with(')') {
                let name = text[..open].trim();
                if valid_identifier(name) {
                    let arguments = split_top_level(&text[open + 1..text.len() - 1], ',')
                        .into_iter()
                        .filter(|argument| !argument.trim().is_empty())
                        .map(|argument| parse_expression(argument.trim(), level, vocabulary, span))
                        .collect::<Result<Vec<_>, _>>()?;
                    return Ok(Statement {
                        span,
                        kind: StatementKind::Call {
                            name: name.to_owned(),
                            arguments,
                        },
                    });
                }
            }
        }
    }

    if level >= Level::Thirteen && begins_command(text, &vocabulary.input) {
        return Err(invalid("input must be assigned to a variable".to_owned()));
    }

    parse_statement(text, span, level, vocabulary)
}

pub(super) fn begins_command(line: &str, command: &str) -> bool {
    line.strip_prefix(command).is_some_and(|rest| {
        rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with(':')
    })
}

pub(super) fn is_clause_line(line: &str, vocabulary: &Vocabulary) -> bool {
    begins_command(line, &vocabulary.else_word) || begins_command(line, &vocabulary.elif)
}

pub(super) fn child_indent(
    lines: &[SourceLine],
    cursor: usize,
    parent_indent: usize,
) -> Option<usize> {
    lines
        .get(cursor)
        .filter(|line| line.indent > parent_indent)
        .map(|line| line.indent)
}

pub(super) fn take_body(
    lines: &[SourceLine],
    cursor: &mut usize,
    parent_indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
    span: Span,
) -> Result<Vec<Statement>, Diagnostic> {
    let indent = child_indent(lines, *cursor, parent_indent).ok_or_else(|| Diagnostic {
        span,
        message: "expected an indented block".to_owned(),
    })?;
    Ok(parse_block(
        lines,
        cursor,
        indent,
        level,
        vocabulary,
        nesting + 1,
        diagnostics,
    ))
}
