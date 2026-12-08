use super::*;

pub(super) fn parse_if_block(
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
