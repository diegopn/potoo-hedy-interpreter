use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn render_parts(
        &mut self,
        parts: &[Part],
        program: &Program,
        environment: &mut Environment,
        span: Span,
    ) -> Result<String, RuntimeError> {
        let mut result = String::new();
        for part in parts {
            match part {
                Part::Template(template) => {
                    result.push_str(&self.render_template(template, program, environment, span)?)
                }
                Part::Literal(text) => result.push_str(text),
                Part::Answer => {
                    result.push_str(environment.last_answer.as_deref().ok_or_else(|| {
                        runtime_error(span, "answer is used before any ask command".to_owned())
                    })?)
                }
                Part::Variable(name) => match environment.get(name) {
                    Some(Value::List(values)) if program.level < Level::Fourteen => {
                        return Err(runtime_error(
                            span,
                            format!("list `{name}` cannot be printed as text"),
                        ));
                    }
                    Some(value) => {
                        write!(&mut result, "{value}").expect("writing to String cannot fail")
                    }
                    None => {
                        return Err(runtime_error(span, format!("undefined variable `{name}`")));
                    }
                },
                Part::RandomList(name) => {
                    let Some(Value::List(items)) = environment.get(name) else {
                        return Err(runtime_error(
                            span,
                            format!("`{name}` is not a declared list"),
                        ));
                    };
                    if items.is_empty() {
                        return Err(runtime_error(
                            span,
                            format!("cannot select a random item from empty list `{name}`"),
                        ));
                    }
                    let value = self.choose_random_item(items, span)?;
                    write!(&mut result, "{value}").expect("writing to String cannot fail");
                }
            }
        }
        Ok(result)
    }

    pub(super) fn render_template(
        &mut self,
        template: &str,
        program: &Program,
        environment: &mut Environment,
        span: Span,
    ) -> Result<String, RuntimeError> {
        let mut result = String::new();
        let mut cursor = 0;
        while cursor < template.len() {
            if let Some((word, word_end)) = read_identifier(template, cursor) {
                let at_start = skip_separators(template, word_end);
                if let Some((at, at_end)) = read_word(template, at_start) {
                    let random_start = skip_separators(template, at_end);
                    if at == program.vocabulary.at {
                        if let Some((random, random_end)) = read_word(template, random_start) {
                            if random == program.vocabulary.random {
                                let Some(Value::List(items)) = environment.get(word) else {
                                    return Err(runtime_error(
                                        span,
                                        format!("`{word}` is not a declared list"),
                                    ));
                                };
                                if items.is_empty() {
                                    return Err(runtime_error(
                                        span,
                                        format!(
                                            "cannot select a random item from empty list `{word}`"
                                        ),
                                    ));
                                }
                                let value = self.choose_random_item(items, span)?;
                                write!(&mut result, "{value}")
                                    .expect("writing to String cannot fail");
                                cursor = random_end;
                                continue;
                            }
                        }
                    }
                }
                if word == program.vocabulary.answer {
                    if let Some(answer) = &environment.last_answer {
                        result.push_str(answer);
                    } else if let Some(Value::Text(answer)) = environment.get(word) {
                        result.push_str(answer);
                    } else {
                        return Err(runtime_error(
                            span,
                            "answer is used before any ask command".to_owned(),
                        ));
                    }
                } else if program.level >= Level::Two {
                    match environment.get(word) {
                        Some(Value::List(_)) if program.level < Level::Fourteen => {
                            return Err(runtime_error(
                                span,
                                format!("list `{word}` cannot be printed as text"),
                            ));
                        }
                        Some(value) => {
                            write!(&mut result, "{value}").expect("writing to String cannot fail")
                        }
                        None => result.push_str(word),
                    }
                } else {
                    result.push_str(word);
                }
                cursor = word_end;
            } else {
                let character = template[cursor..]
                    .chars()
                    .next()
                    .expect("cursor is in bounds");
                result.push(character);
                cursor += character.len_utf8();
            }
        }
        Ok(result)
    }
}
