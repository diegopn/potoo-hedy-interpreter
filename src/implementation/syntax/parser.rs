pub fn parse(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Program, Vec<Diagnostic>> {
    if level >= Level::Five {
        return parse_advanced(source, level, vocabulary);
    }

    let mut statements = Vec::new();
    let mut diagnostics = Vec::new();

    for (line_index, raw_line) in source.lines().enumerate() {
        let line_number = line_index + 1;
        let without_comment = strip_comment(raw_line);
        let line = trim_source_line(without_comment);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let span = Span {
            line: line_number,
            column: raw_line.len() - raw_line.trim_start().len() + 1,
        };
        match parse_statement(line, span, level, vocabulary) {
            Ok(statement) => statements.push(statement),
            Err(diagnostic) => diagnostics.push(diagnostic),
        }
    }

    if diagnostics.is_empty() {
        Ok(Program {
            level,
            vocabulary: vocabulary.clone(),
            statements,
        })
    } else {
        Err(diagnostics)
    }
}

#[derive(Clone, Debug)]
struct SourceLine {
    text: String,
    indent: usize,
    span: Span,
}

fn parse_advanced(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
) -> Result<Program, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut lines = Vec::new();
    for (line_index, raw_line) in source.lines().enumerate() {
        let leading = raw_line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .count();
        let prefix = &raw_line[..raw_line
            .char_indices()
            .nth(leading)
            .map_or(raw_line.len(), |(index, _)| index)];
        if prefix.contains('\t') {
            diagnostics.push(Diagnostic {
                span: Span {
                    line: line_index + 1,
                    column: 1,
                },
                message: "tabs cannot be used for Hedy indentation".to_owned(),
            });
        }
        let without_comment = strip_comment(raw_line);
        let content = trim_source_line(without_comment);
        if content.is_empty() {
            continue;
        }
        let indent = without_comment.len() - without_comment.trim_start().len();
        lines.push(SourceLine {
            text: content.to_owned(),
            indent,
            span: Span {
                line: line_index + 1,
                column: indent + 1,
            },
        });
    }

    let mut cursor = 0;
    let statements = parse_block(
        &lines,
        &mut cursor,
        0,
        level,
        vocabulary,
        0,
        &mut diagnostics,
    );
    if cursor < lines.len() {
        diagnostics.push(Diagnostic {
            span: lines[cursor].span,
            message: "unexpected indentation".to_owned(),
        });
    }
    if diagnostics.is_empty() {
        Ok(Program {
            level,
            vocabulary: vocabulary.clone(),
            statements,
        })
    } else {
        Err(diagnostics)
    }
}

fn is_quote_open(character: char) -> bool {
    matches!(
        character,
        '\'' | '"' | '‘' | '“' | '„' | '”' | '«' | '《' | '「'
    )
}

fn is_quote_close(open: char, close: char) -> bool {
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

fn find_quote_close(source: &str, start: usize, open: char) -> Option<(usize, usize)> {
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

fn is_comma(character: char) -> bool {
    matches!(character, ',' | '،' | '，' | '、')
}

fn trim_source_line(source: &str) -> &str {
    let bytes = source.as_bytes();
    let has_ascii_whitespace_at_edge = bytes
        .first()
        .is_some_and(|byte| byte.is_ascii_whitespace())
        || bytes.last().is_some_and(|byte| byte.is_ascii_whitespace());

    if has_ascii_whitespace_at_edge {
        source.trim_ascii().trim()
    } else {
        source.trim()
    }
}

fn strip_comment(line: &str) -> &str {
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

fn parse_block(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Statement> {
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
            parse_define_block(lines, cursor, indent, level, vocabulary, diagnostics)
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

fn parse_advanced_statement(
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

fn begins_command(line: &str, command: &str) -> bool {
    line.strip_prefix(command).is_some_and(|rest| {
        rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with(':')
    })
}

fn is_clause_line(line: &str, vocabulary: &Vocabulary) -> bool {
    begins_command(line, &vocabulary.else_word) || begins_command(line, &vocabulary.elif)
}

fn child_indent(lines: &[SourceLine], cursor: usize, parent_indent: usize) -> Option<usize> {
    lines
        .get(cursor)
        .filter(|line| line.indent > parent_indent)
        .map(|line| line.indent)
}

fn take_body(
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

fn parse_if_block(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Statement, Diagnostic> {
    let line = lines[*cursor].clone();
    *cursor += 1;
    let mut remainder = line.text[vocabulary.if_word.len()..].trim();
    if level >= Level::Thirteen {
        if !remainder.ends_with(':') {
            return Err(Diagnostic {
                span: line.span,
                message: "Python-style if statements require a trailing colon".to_owned(),
            });
        }
        remainder = remainder[..remainder.len() - 1].trim_end();
    }
    if level >= Level::Thirteen {
        let condition_text = remainder.trim();
        let pressed_suffix = format!(" {} {}", vocabulary.is, vocabulary.pressed);
        if let Some(key) = condition_text.strip_suffix(&pressed_suffix) {
            let key = key.trim();
            if !valid_identifier(key) {
                return Err(Diagnostic {
                    span: line.span,
                    message: "pressed-key conditions require a key name".to_owned(),
                });
            }
            let body = take_body(
                lines,
                cursor,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
                line.span,
            )?;
            let otherwise = if let Some(clause) = lines
                .get(*cursor)
                .filter(|clause| {
                    clause.indent == indent && begins_command(&clause.text, &vocabulary.else_word)
                })
                .cloned()
            {
                *cursor += 1;
                let tail = clause.text[vocabulary.else_word.len()..].trim();
                if !tail.is_empty() && tail != ":" {
                    return Err(Diagnostic {
                        span: clause.span,
                        message: "pressed-key else branches use an indented block".to_owned(),
                    });
                }
                take_body(
                    lines,
                    cursor,
                    indent,
                    level,
                    vocabulary,
                    nesting,
                    diagnostics,
                    clause.span,
                )?
            } else {
                Vec::new()
            };
            return Ok(Statement {
                span: line.span,
                kind: StatementKind::IfPressed {
                    key: key.to_owned(),
                    body,
                    otherwise,
                },
            });
        }
    }
    if level <= Level::Eight {
        let inline = (level == Level::Five)
            .then(|| split_inline_if(remainder, level, vocabulary, line.span))
            .flatten();
        let (condition_text, body_text, inline_else) = if let Some(inline) = inline {
            (inline.0, Some(inline.1), inline.2)
        } else {
            (remainder.trim(), None, None)
        };
        let condition = parse_condition(condition_text, level, vocabulary, line.span)?;
        let body = take_simple_body(
            lines,
            cursor,
            indent,
            body_text,
            line.span,
            level,
            vocabulary,
            nesting,
            diagnostics,
        )?;
        let mut branches = vec![(condition, body)];
        let mut otherwise = if let Some(text) = inline_else {
            vec![parse_inline_simple(
                text,
                line.span,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
            )?]
        } else {
            Vec::new()
        };
        while inline_else.is_none() {
            let Some(clause) = lines.get(*cursor).filter(|clause| clause.indent == indent) else {
                break;
            };
            if begins_command(&clause.text, &vocabulary.elif) && level >= Level::Six {
                let clause = clause.clone();
                *cursor += 1;
                let clause_text = clause.text[vocabulary.elif.len()..].trim();
                let condition = parse_condition(clause_text, level, vocabulary, clause.span)?;
                let body = take_simple_body(
                    lines,
                    cursor,
                    indent,
                    None,
                    clause.span,
                    level,
                    vocabulary,
                    nesting,
                    diagnostics,
                )?;
                branches.push((condition, body));
            } else if begins_command(&clause.text, &vocabulary.else_word) {
                let clause = clause.clone();
                *cursor += 1;
                let tail = clause.text[vocabulary.else_word.len()..].trim();
                otherwise = if !tail.is_empty() {
                    if level != Level::Five {
                        return Err(Diagnostic {
                            span: clause.span,
                            message: "else commands must be on the next line from level 6"
                                .to_owned(),
                        });
                    }
                    vec![parse_inline_simple(
                        tail,
                        clause.span,
                        indent,
                        level,
                        vocabulary,
                        nesting,
                        diagnostics,
                    )?]
                } else {
                    take_simple_body(
                        lines,
                        cursor,
                        indent,
                        None,
                        clause.span,
                        level,
                        vocabulary,
                        nesting,
                        diagnostics,
                    )?
                };
                break;
            } else {
                break;
            }
        }
        return Ok(Statement {
            span: line.span,
            kind: StatementKind::If {
                branches,
                otherwise,
            },
        });
    }
    if remainder.ends_with(':') {
        if level < Level::Thirteen {
            return Err(Diagnostic {
                span: line.span,
                message: "colons are introduced at Hedy level 13".to_owned(),
            });
        }
        remainder = remainder[..remainder.len() - 1].trim_end();
    }
    if nesting > 0 && level < Level::Ten {
        return Err(Diagnostic {
            span: line.span,
            message: "nested blocks are introduced at Hedy level 10".to_owned(),
        });
    }
    let condition = parse_condition(remainder, level, vocabulary, line.span)?;
    let body = take_body(
        lines,
        cursor,
        indent,
        level,
        vocabulary,
        nesting,
        diagnostics,
        line.span,
    )?;
    let mut branches = vec![(condition, body)];
    let mut otherwise = Vec::new();
    while let Some(clause) = lines.get(*cursor).filter(|clause| clause.indent == indent) {
        if begins_command(&clause.text, &vocabulary.elif) {
            if level < Level::Six {
                return Err(Diagnostic {
                    span: clause.span,
                    message: "elif is introduced at Hedy level 6".to_owned(),
                });
            }
            let clause = clause.clone();
            *cursor += 1;
            let mut condition_text = clause.text[vocabulary.elif.len()..].trim();
            if level >= Level::Thirteen && !condition_text.ends_with(':') {
                return Err(Diagnostic {
                    span: clause.span,
                    message: "Python-style elif clauses require a trailing colon".to_owned(),
                });
            }
            if condition_text.ends_with(':') && level >= Level::Thirteen {
                condition_text = condition_text[..condition_text.len() - 1].trim_end();
            }
            let condition = parse_condition(condition_text, level, vocabulary, clause.span)?;
            let body = take_body(
                lines,
                cursor,
                indent,
                level,
                vocabulary,
                nesting,
                diagnostics,
                clause.span,
            )?;
            branches.push((condition, body));
        } else if begins_command(&clause.text, &vocabulary.else_word) {
            let clause = clause.clone();
            *cursor += 1;
            let tail = clause.text[vocabulary.else_word.len()..].trim();
            if level >= Level::Thirteen && tail != ":" {
                return Err(Diagnostic {
                    span: clause.span,
                    message: "Python-style else clauses require a trailing colon".to_owned(),
                });
            }
            if !tail.is_empty() && !tail.starts_with(':') {
                if level != Level::Five {
                    return Err(Diagnostic {
                        span: clause.span,
                        message: "else must start an indented block".to_owned(),
                    });
                }
                let tail = tail.strip_prefix(':').unwrap_or(tail).trim();
                let body_line = SourceLine {
                    text: tail.to_owned(),
                    indent,
                    span: clause.span,
                };
                otherwise = vec![parse_advanced_statement(&body_line, level, vocabulary)?];
            } else {
                if tail.starts_with(':') && level < Level::Thirteen {
                    return Err(Diagnostic {
                        span: clause.span,
                        message: "colons are introduced at Hedy level 13".to_owned(),
                    });
                }
                otherwise = take_body(
                    lines,
                    cursor,
                    indent,
                    level,
                    vocabulary,
                    nesting,
                    diagnostics,
                    clause.span,
                )?;
            }
            break;
        } else {
            break;
        }
    }
    Ok(Statement {
        span: line.span,
        kind: StatementKind::If {
            branches,
            otherwise,
        },
    })
}

fn parse_repeat_block(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Statement, Diagnostic> {
    let line = lines[*cursor].clone();
    *cursor += 1;
    if !(Level::Eight..Level::Thirteen).contains(&level) {
        return Err(Diagnostic {
            span: line.span,
            message: "repeat syntax is available from Hedy levels 8 through 12".to_owned(),
        });
    }
    let rest = line.text[vocabulary.repeat.len()..].trim();
    let times = format!(" {}", vocabulary.times);
    if let Some((count, inline)) = rest.split_once(&times) {
        let count = parse_legacy_value(count.trim(), level, vocabulary, line.span)?;
        if !inline.trim().is_empty() {
            if level != Level::Eight {
                return Err(Diagnostic {
                    span: line.span,
                    message: "inline repeat commands are available only at Hedy level 8".to_owned(),
                });
            }
            let child = SourceLine {
                text: inline.trim().to_owned(),
                indent,
                span: line.span,
            };
            let body = vec![parse_advanced_statement(&child, level, vocabulary)?];
            return Ok(Statement {
                span: line.span,
                kind: StatementKind::Repeat { count, body },
            });
        }
        if level < Level::Nine {
            return Err(Diagnostic {
                span: line.span,
                message: "repeating multiple lines is introduced at Hedy level 9".to_owned(),
            });
        }
        if nesting > 0 && level < Level::Ten {
            return Err(Diagnostic {
                span: line.span,
                message: "nested blocks are introduced at Hedy level 10".to_owned(),
            });
        }
        let body = take_body(
            lines,
            cursor,
            indent,
            level,
            vocabulary,
            nesting,
            diagnostics,
            line.span,
        )?;
        return Ok(Statement {
            span: line.span,
            kind: StatementKind::Repeat { count, body },
        });
    }
    Err(Diagnostic {
        span: line.span,
        message: "repeat syntax requires a count and `times`".to_owned(),
    })
}

fn parse_for_block(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Statement, Diagnostic> {
    let line = lines[*cursor].clone();
    *cursor += 1;
    if level < Level::Eleven || level == Level::Thirteen {
        return Err(Diagnostic {
            span: line.span,
            message: "for loops are available at levels 11–12 and 14–16".to_owned(),
        });
    }
    if level >= Level::Fourteen && !line.text.ends_with(':') {
        return Err(Diagnostic {
            span: line.span,
            message: "Python-style for loops require a trailing colon".to_owned(),
        });
    }
    let body = take_body(
        lines,
        cursor,
        indent,
        level,
        vocabulary,
        nesting,
        diagnostics,
        line.span,
    )?;
    let rest = line.text[vocabulary.for_word.len()..].trim();
    if let Some((variable, source)) = rest.split_once(&format!(" {} ", vocabulary.in_word)) {
        let variable = variable.trim();
        if !valid_identifier(variable) {
            return Err(Diagnostic {
                span: line.span,
                message: "for loop requires a variable name".to_owned(),
            });
        }
        let source = source.trim().trim_end_matches(':').trim();
        if level >= Level::Fourteen && source.starts_with(&vocabulary.range) {
            if let Some(arguments) = call_arguments(source, &vocabulary.range) {
                let args = split_top_level(arguments, ',');
                if args.len() != 2 {
                    return Err(Diagnostic {
                        span: line.span,
                        message: "range requires a start and stop value".to_owned(),
                    });
                }
                let start = parse_expression(args[0].trim(), level, vocabulary, line.span)?;
                let end = parse_expression(args[1].trim(), level, vocabulary, line.span)?;
                let step = None;
                let end_inclusive = false;
                return Ok(Statement {
                    span: line.span,
                    kind: StatementKind::ForRange {
                        variable: variable.to_owned(),
                        start,
                        end,
                        step,
                        end_inclusive,
                        body,
                    },
                });
            }
        }
        if valid_identifier(source) {
            return Ok(Statement {
                span: line.span,
                kind: StatementKind::ForList {
                    variable: variable.to_owned(),
                    list: source.to_owned(),
                    body,
                },
            });
        }
    }
    Err(Diagnostic {
        span: line.span,
        message: "for syntax requires `variable in list` or a documented range".to_owned(),
    })
}

fn parse_while_block(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    nesting: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Statement, Diagnostic> {
    let line = lines[*cursor].clone();
    *cursor += 1;
    if level < Level::Sixteen {
        return Err(Diagnostic {
            span: line.span,
            message: "while is introduced at Hedy level 16".to_owned(),
        });
    }
    let mut condition_text = line.text[vocabulary.while_word.len()..].trim();
    if condition_text.ends_with(':') {
        condition_text = condition_text[..condition_text.len() - 1].trim_end();
    }
    let condition = parse_condition(condition_text, level, vocabulary, line.span)?;
    let body = take_body(
        lines,
        cursor,
        indent,
        level,
        vocabulary,
        nesting,
        diagnostics,
        line.span,
    )?;
    Ok(Statement {
        span: line.span,
        kind: StatementKind::While { condition, body },
    })
}

fn parse_define_block(
    lines: &[SourceLine],
    cursor: &mut usize,
    indent: usize,
    level: Level,
    vocabulary: &Vocabulary,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Statement, Diagnostic> {
    let line = lines[*cursor].clone();
    *cursor += 1;
    if level < Level::Twelve {
        return Err(Diagnostic {
            span: line.span,
            message: "functions are introduced at Hedy level 12".to_owned(),
        });
    }
    let python_syntax = begins_command(&line.text, "def");
    let rest = if python_syntax {
        if level < Level::Fifteen {
            return Err(Diagnostic {
                span: line.span,
                message: "Python-style function syntax is introduced at Hedy level 15".to_owned(),
            });
        }
        if !line.text.ends_with(':') {
            return Err(Diagnostic {
                span: line.span,
                message: "Python-style function definitions require a trailing colon".to_owned(),
            });
        }
        &line.text[3..]
    } else {
        if level != Level::Twelve {
            return Err(Diagnostic {
                span: line.span,
                message: "define syntax is available only at Hedy level 12".to_owned(),
            });
        }
        &line.text[vocabulary.define.len()..]
    };
    let rest = rest.trim().trim_end_matches(':').trim();
    let (name, parameters) = if let Some(open) = rest.find('(') {
        if !python_syntax {
            return Err(Diagnostic {
                span: line.span,
                message: "level 12 functions do not take parameters".to_owned(),
            });
        }
        let name = rest[..open].trim();
        let close = rest.rfind(')').ok_or_else(|| Diagnostic {
            span: line.span,
            message: "missing `)` in function definition".to_owned(),
        })?;
        let parameters = split_top_level(&rest[open + 1..close], ',')
            .into_iter()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        (name, parameters)
    } else if !python_syntax {
        let delimiter = format!(" {} ", vocabulary.with);
        if rest.contains(&delimiter) {
            return Err(Diagnostic {
                span: line.span,
                message:
                    "level 12 functions do not take parameters; parameters are introduced at level 15"
                        .to_owned(),
            });
        }
        (rest, Vec::new())
    } else {
        if level >= Level::Fifteen && rest.contains(' ') {
            return Err(Diagnostic {
                span: line.span,
                message: "function parameters must be enclosed in parentheses".to_owned(),
            });
        }
        (rest, Vec::new())
    };
    if !valid_identifier(name)
        || parameters
            .iter()
            .any(|parameter| !valid_identifier(parameter))
    {
        return Err(Diagnostic {
            span: line.span,
            message: "invalid function or parameter name".to_owned(),
        });
    }
    let body = take_body(
        lines,
        cursor,
        indent,
        level,
        vocabulary,
        0,
        diagnostics,
        line.span,
    )?;
    Ok(Statement {
        span: line.span,
        kind: StatementKind::Define {
            name: name.to_owned(),
            parameters,
            body,
        },
    })
}

fn split_inline_if<'a>(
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

fn split_once_outside_quotes<'a>(source: &'a str, delimiter: &str) -> Option<(&'a str, &'a str)> {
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

fn take_simple_body(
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

fn parse_inline_simple(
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

fn split_assignment_operator<'a>(
    line: &'a str,
    level: Level,
    vocabulary: &Vocabulary,
) -> Option<(&'a str, &'a str)> {
    if level >= Level::Seven {
        for (index, character) in line.char_indices() {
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
        if let Some((left, right)) = line.split_once(&delimiter) {
            if !left.trim().is_empty() && !right.trim().is_empty() {
                return Some((left.trim(), right.trim()));
            }
        }
        return None;
    }
    let delimiter = format!(" {} ", vocabulary.is);
    let (left, right) = line.split_once(&delimiter)?;
    Some((left.trim(), right.trim()))
}

fn call_arguments<'a>(line: &'a str, command: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(command)?.trim_start();
    let rest = rest.strip_prefix('(')?;
    let close = rest.rfind(')')?;
    if !rest[close + 1..].trim().is_empty() {
        return None;
    }
    Some(&rest[..close])
}

fn parse_print_arguments(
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

fn parse_legacy_print(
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

fn parse_output_expression(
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

fn parse_interpolated_expressions(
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

fn unescape_string(value: &str) -> String {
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

fn split_top_level(source: &str, separator: char) -> Vec<&str> {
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
