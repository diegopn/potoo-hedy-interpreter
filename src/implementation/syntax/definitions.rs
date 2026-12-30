use super::*;

pub(super) fn parse_define_block(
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
        if !rest[close + 1..].trim().is_empty() {
            return Err(Diagnostic {
                span: line.span,
                message: "unexpected text after function parameters".to_owned(),
            });
        }
        let raw = &rest[open + 1..close];
        let parameters = if raw.trim().is_empty() {
            Vec::new()
        } else {
            split_top_level(raw, ',')
                .into_iter()
                .map(str::trim)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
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
        if python_syntax {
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
            .enumerate()
            .any(|(index, name)| parameters[..index].contains(name))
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
        nesting,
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
