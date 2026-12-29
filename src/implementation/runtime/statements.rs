use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn execute_block(
        &mut self,
        statements: &[Statement],
        program: &Program,
        environment: &mut Environment,
    ) -> Result<Flow, RuntimeError> {
        if self.stack_depth >= 48 {
            return Err(runtime_error(
                statements
                    .first()
                    .map_or(Span::default(), |statement| statement.span),
                "execution depth limit exceeded".to_owned(),
            ));
        }
        self.stack_depth += 1;
        let result = self.execute_block_inner(statements, program, environment);
        self.stack_depth -= 1;
        result
    }

    fn execute_block_inner(
        &mut self,
        statements: &[Statement],
        program: &Program,
        environment: &mut Environment,
    ) -> Result<Flow, RuntimeError> {
        for statement in statements {
            if let StatementKind::Define {
                name,
                parameters,
                body,
            } = &statement.kind
            {
                if environment.functions.contains_key(name) {
                    return Err(runtime_error(
                        statement.span,
                        format!("function `{name}` is defined more than once"),
                    ));
                }
                environment.functions.insert(
                    name.clone(),
                    Arc::new(Function {
                        parameters: parameters.clone(),
                        body: body.clone(),
                    }),
                );
                continue;
            }
            if environment.executed_statements >= self.statement_limit {
                return Err(runtime_error(
                    statement.span,
                    format!(
                        "execution stopped after {} statements",
                        self.statement_limit
                    ),
                ));
            }
            environment.executed_statements += 1;
            match self.execute_statement(statement, program, environment)? {
                Flow::Continue => {}
                returned @ Flow::Return(_) => return Ok(returned),
            }
        }
        Ok(Flow::Continue)
    }

    pub(super) fn execute_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<Flow, RuntimeError> {
        match &statement.kind {
            StatementKind::Print(_)
            | StatementKind::PrintExpressions(_)
            | StatementKind::Echo(_) => {
                self.execute_output_statement(statement, program, environment)?;
            }
            StatementKind::Ask { .. } => {
                self.execute_input_statement(statement, program, environment)?;
            }
            StatementKind::Assign { .. } | StatementKind::AssignExpression { .. } => {
                self.execute_assignment_statement(statement, program, environment)?;
            }
            StatementKind::AddTo { .. } | StatementKind::RemoveFrom { .. } => {
                self.execute_list_statement(statement, program, environment)?;
            }
            StatementKind::Sleep(_) | StatementKind::SleepExpression(_) => {
                self.execute_sleep_statement(statement, program, environment)?;
            }
            StatementKind::Forward(_)
            | StatementKind::ForwardExpression(_)
            | StatementKind::Turn(_)
            | StatementKind::TurnExpression(_)
            | StatementKind::Play(_)
            | StatementKind::PlayExpression(_)
            | StatementKind::Clear
            | StatementKind::Color(_)
            | StatementKind::ColorExpression(_) => {
                self.execute_turtle_statement(statement, program, environment)?;
            }
            StatementKind::If { .. } | StatementKind::IfPressed { .. } => {
                return self.execute_conditional_statement(statement, program, environment);
            }
            StatementKind::Repeat { .. }
            | StatementKind::ForList { .. }
            | StatementKind::ForRange { .. }
            | StatementKind::While { .. } => {
                return self.execute_loop_statement(statement, program, environment);
            }
            StatementKind::Define { .. } => {}
            StatementKind::Call { name, arguments } => {
                self.execute_function_call(name, arguments, program, environment, statement.span)?;
            }
            StatementKind::Return(expression) => {
                return self.execute_return_statement(expression, statement, program, environment);
            }
        }
        Ok(Flow::Continue)
    }

    fn execute_output_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<(), RuntimeError> {
        let span = statement.span;
        match &statement.kind {
            StatementKind::Print(parts) => {
                let text = self.render_parts(parts, program, environment, span)?;
                self.host
                    .output(&text)
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::PrintExpressions(expressions) => {
                let mut text = String::new();
                for (index, expression) in expressions.iter().enumerate() {
                    if index > 0 && program.level >= Level::Thirteen {
                        text.push(' ');
                    }
                    let value = self.evaluate(expression, program, environment, span)?;
                    write!(&mut text, "{value}").expect("writing to String cannot fail");
                }
                self.host
                    .output(&text)
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::Echo(prefix) => {
                let answer = environment.last_answer.as_deref().ok_or_else(|| {
                    runtime_error(span, "echo is used before any ask command".to_owned())
                })?;
                let text = if prefix.is_empty() {
                    answer.to_owned()
                } else {
                    format!("{prefix} {answer}")
                };
                self.host
                    .output(&text)
                    .map_err(|message| runtime_error(span, message))?;
            }
            _ => unreachable!("output dispatcher received a non-output statement"),
        }
        Ok(())
    }

    fn execute_input_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<(), RuntimeError> {
        let span = statement.span;
        let StatementKind::Ask { target, prompt } = &statement.kind else {
            unreachable!("input dispatcher received a non-input statement");
        };
        let text = self.render_parts(prompt, program, environment, span)?;
        let answer = self
            .host
            .input(&text)
            .map_err(|message| runtime_error(span, message))?;
        environment.last_answer = Some(answer.clone());
        environment.set(
            program.vocabulary.answer.clone(),
            Value::Text(answer.clone()),
        );
        if let Some(name) = target {
            environment.set(name.clone(), Value::Text(answer));
        }
        Ok(())
    }

    fn execute_assignment_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<(), RuntimeError> {
        let span = statement.span;
        match &statement.kind {
            StatementKind::Assign { name, value } => {
                let value = match value {
                    Assignment::Parts(parts) => {
                        Value::Text(self.render_parts(parts, program, environment, span)?)
                    }
                    Assignment::List(items) => Value::List(
                        items
                            .iter()
                            .map(|parts| {
                                self.render_parts(parts, program, environment, span)
                                    .map(Value::Text)
                            })
                            .collect::<Result<Vec<_>, _>>()?,
                    ),
                };
                environment.set(name.clone(), value);
            }
            StatementKind::AssignExpression { name, expression } => {
                let value = self.evaluate(expression, program, environment, span)?;
                environment.set(name.clone(), value);
            }
            _ => unreachable!("assignment dispatcher received a non-assignment statement"),
        }
        Ok(())
    }

    fn execute_list_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<(), RuntimeError> {
        let span = statement.span;
        match &statement.kind {
            StatementKind::AddTo { item, list } => {
                let item = Value::Text(self.render_parts(item, program, environment, span)?);
                let Some(Value::List(items)) = environment.get_mut(list) else {
                    return Err(runtime_error(
                        span,
                        format!("`{list}` is not a declared list"),
                    ));
                };
                items.push(item);
            }
            StatementKind::RemoveFrom { item, list } => {
                let item = Value::Text(self.render_parts(item, program, environment, span)?);
                let Some(Value::List(items)) = environment.get_mut(list) else {
                    return Err(runtime_error(
                        span,
                        format!("`{list}` is not a declared list"),
                    ));
                };
                if let Some(index) = items.iter().position(|candidate| candidate == &item) {
                    items.remove(index);
                } else {
                    return Err(runtime_error(
                        span,
                        format!("`{item}` is not in list `{list}`"),
                    ));
                }
            }
            _ => unreachable!("list dispatcher received a non-list statement"),
        }
        Ok(())
    }

    fn execute_sleep_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<(), RuntimeError> {
        let span = statement.span;
        match &statement.kind {
            StatementKind::Sleep(seconds) => self
                .host
                .sleep(*seconds)
                .map_err(|message| runtime_error(span, message))?,
            StatementKind::SleepExpression(expression) => {
                let seconds = numeric_value(
                    self.evaluate(expression, program, environment, span)?,
                    "sleep",
                    span,
                )?;
                if seconds < 0.0 {
                    return Err(runtime_error(
                        span,
                        "sleep duration cannot be negative".to_owned(),
                    ));
                }
                self.host
                    .sleep(seconds)
                    .map_err(|message| runtime_error(span, message))?;
            }
            _ => unreachable!("sleep dispatcher received a non-sleep statement"),
        }
        Ok(())
    }

    fn execute_turtle_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<(), RuntimeError> {
        let span = statement.span;
        match &statement.kind {
            StatementKind::Forward(steps) => self
                .host
                .turtle_forward(*steps)
                .map_err(|message| runtime_error(span, message))?,
            StatementKind::ForwardExpression(expression) => {
                let steps = numeric_value(
                    self.evaluate(expression, program, environment, span)?,
                    "forward",
                    span,
                )?;
                self.host
                    .turtle_forward(steps)
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::Turn(turn) => self
                .host
                .turtle_turn(*turn)
                .map_err(|message| runtime_error(span, message))?,
            StatementKind::TurnExpression(expression) => {
                let degrees = numeric_value(
                    self.evaluate(expression, program, environment, span)?,
                    "turn",
                    span,
                )?;
                self.host
                    .turtle_turn(Turn::Degrees(degrees))
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::Play(note) => self
                .host
                .play_note(note)
                .map_err(|message| runtime_error(span, message))?,
            StatementKind::PlayExpression(expression) => {
                let note = self
                    .evaluate(expression, program, environment, span)?
                    .to_string();
                self.host
                    .play_note(&note)
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::Clear => self
                .host
                .turtle_clear()
                .map_err(|message| runtime_error(span, message))?,
            StatementKind::Color(parts) => {
                let color = self.render_parts(parts, program, environment, span)?;
                self.host
                    .turtle_color(&color)
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::ColorExpression(expression) => {
                let color = self
                    .evaluate(expression, program, environment, span)?
                    .to_string();
                self.host
                    .turtle_color(&color)
                    .map_err(|message| runtime_error(span, message))?;
            }
            _ => unreachable!("turtle dispatcher received a non-turtle statement"),
        }
        Ok(())
    }

    fn execute_function_call(
        &mut self,
        name: &str,
        arguments: &[Expression],
        program: &Program,
        environment: &mut Environment,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let _ = self.call_function(name, arguments, program, environment, span)?;
        Ok(())
    }

    fn execute_return_statement(
        &mut self,
        expression: &Option<Expression>,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<Flow, RuntimeError> {
        let span = statement.span;
        if self.call_depth == 0 {
            return Err(runtime_error(
                span,
                "return can only be used inside a function".to_owned(),
            ));
        }
        let value = expression
            .as_ref()
            .map(|expression| self.evaluate(expression, program, environment, span))
            .transpose()?;
        Ok(Flow::Return(value))
    }

    fn execute_conditional_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<Flow, RuntimeError> {
        let span = statement.span;
        match &statement.kind {
            StatementKind::If {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    if self
                        .evaluate(condition, program, environment, span)?
                        .as_boolean()
                        .map_err(|message| runtime_error(span, message))?
                    {
                        return self.execute_block(body, program, environment);
                    }
                }
                self.execute_block(otherwise, program, environment)
            }
            StatementKind::IfPressed {
                key,
                body,
                otherwise,
            } => {
                let pressed = self
                    .host
                    .key_pressed(key)
                    .map_err(|message| runtime_error(span, message))?;
                if pressed {
                    self.execute_block(body, program, environment)
                } else {
                    self.execute_block(otherwise, program, environment)
                }
            }
            _ => unreachable!("conditional dispatcher received a non-conditional statement"),
        }
    }

    fn execute_loop_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<Flow, RuntimeError> {
        let span = statement.span;
        match &statement.kind {
            StatementKind::Repeat { count, body } => {
                let count = integer_value(
                    self.evaluate(count, program, environment, span)?,
                    "repeat count",
                    span,
                )?;
                if count < 0 {
                    return Err(runtime_error(
                        span,
                        "repeat count cannot be negative".to_owned(),
                    ));
                }
                for _ in 0..count {
                    if let returned @ Flow::Return(_) =
                        self.execute_block(body, program, environment)?
                    {
                        return Ok(returned);
                    }
                }
            }
            StatementKind::ForList {
                variable,
                list,
                body,
            } => {
                let Some(Value::List(items)) = environment.get(list).cloned() else {
                    return Err(runtime_error(span, format!("`{list}` is not a list")));
                };
                for item in items {
                    environment.set(variable.clone(), item);
                    if let returned @ Flow::Return(_) =
                        self.execute_block(body, program, environment)?
                    {
                        return Ok(returned);
                    }
                }
            }
            StatementKind::ForRange {
                variable,
                start,
                end,
                step,
                end_inclusive,
                body,
            } => {
                let start = integer_value(
                    self.evaluate(start, program, environment, span)?,
                    "range start",
                    span,
                )?;
                let end = integer_value(
                    self.evaluate(end, program, environment, span)?,
                    "range end",
                    span,
                )?;
                let step = if let Some(step) = step {
                    integer_value(
                        self.evaluate(step, program, environment, span)?,
                        "range step",
                        span,
                    )?
                } else {
                    1
                };
                if step == 0 {
                    return Err(runtime_error(span, "range step cannot be zero".to_owned()));
                }
                let mut current = start;
                while if step > 0 {
                    if *end_inclusive {
                        current <= end
                    } else {
                        current < end
                    }
                } else if *end_inclusive {
                    current >= end
                } else {
                    current > end
                } {
                    environment.set(variable.clone(), Value::Number(current as f64));
                    if let returned @ Flow::Return(_) =
                        self.execute_block(body, program, environment)?
                    {
                        return Ok(returned);
                    }
                    current = current
                        .checked_add(step)
                        .ok_or_else(|| runtime_error(span, "range value overflow".to_owned()))?;
                }
            }
            StatementKind::While { condition, body } => loop {
                if !self
                    .evaluate(condition, program, environment, span)?
                    .as_boolean()
                    .map_err(|message| runtime_error(span, message))?
                {
                    break;
                }
                if let returned @ Flow::Return(_) =
                    self.execute_block(body, program, environment)?
                {
                    return Ok(returned);
                }
            },
            _ => unreachable!("loop dispatcher received a non-loop statement"),
        }
        Ok(Flow::Continue)
    }
}
