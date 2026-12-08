use super::*;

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
