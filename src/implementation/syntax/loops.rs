use super::*;

pub(super) fn parse_repeat_block(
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

pub(super) fn parse_for_block(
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

pub(super) fn parse_while_block(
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
