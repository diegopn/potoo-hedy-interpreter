use super::*;

impl<H: Host> Interpreter<H> {
    pub(super) fn evaluate(
        &mut self,
        expression: &Expression,
        program: &Program,
        environment: &mut Environment,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        if self.stack_depth >= 48 {
            return Err(runtime_error(
                span,
                "execution depth limit exceeded".to_owned(),
            ));
        }
        self.stack_depth += 1;
        let result = self.evaluate_inner(expression, program, environment, span);
        self.stack_depth -= 1;
        result
    }

    fn evaluate_inner(
        &mut self,
        expression: &Expression,
        program: &Program,
        environment: &mut Environment,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        match expression {
            Expression::Literal(value) => Ok(value.clone()),
            Expression::List(expressions) => expressions
                .iter()
                .map(|expression| self.evaluate(expression, program, environment, span))
                .collect::<Result<Vec<_>, _>>()
                .map(Value::List),
            Expression::Concatenate(expressions) => {
                let mut text = String::new();
                for expression in expressions {
                    let value = self.evaluate(expression, program, environment, span)?;
                    write!(&mut text, "{value}").expect("writing to String cannot fail");
                }
                Ok(Value::Text(text))
            }
            Expression::Name(name) => match environment.get(name) {
                Some(value) => Ok(value.clone()),
                None if program.level <= Level::Twelve => Ok(Value::Text(name.clone())),
                None => Err(runtime_error(span, format!("undefined variable `{name}`"))),
            },
            Expression::RandomList(list_expression) => {
                if let Expression::Name(name) = list_expression.as_ref() {
                    let Some(Value::List(items)) = environment.get(name) else {
                        return Err(runtime_error(
                            span,
                            "random selection requires a list".to_owned(),
                        ));
                    };
                    if items.is_empty() {
                        return Err(runtime_error(
                            span,
                            "cannot choose from an empty list".to_owned(),
                        ));
                    }
                    self.choose_random_item(items, span)
                } else {
                    let value = self.evaluate(list_expression, program, environment, span)?;
                    let Value::List(items) = value else {
                        return Err(runtime_error(
                            span,
                            "random selection requires a list".to_owned(),
                        ));
                    };
                    if items.is_empty() {
                        return Err(runtime_error(
                            span,
                            "cannot choose from an empty list".to_owned(),
                        ));
                    }
                    self.choose_random_item(&items, span)
                }
            }
            Expression::Index(list_expression, index_expression) => {
                if let Expression::Name(name) = list_expression.as_ref()
                    && matches!(
                        index_expression.as_ref(),
                        Expression::Literal(_) | Expression::Name(_)
                    )
                    && matches!(environment.get(name), Some(Value::List(_)))
                {
                    // Simple indices cannot change the list while they are evaluated.
                    let index = integer_value(
                        self.evaluate(index_expression, program, environment, span)?,
                        "list index",
                        span,
                    )?;
                    let Some(Value::List(items)) = environment.get(name) else {
                        unreachable!();
                    };
                    return indexed_value(items, index, span);
                }
                let value = self.evaluate(list_expression, program, environment, span)?;
                let index = integer_value(
                    self.evaluate(index_expression, program, environment, span)?,
                    "list index",
                    span,
                )?;
                let Value::List(items) = value else {
                    return Err(runtime_error(span, "indexing requires a list".to_owned()));
                };
                indexed_value(&items, index, span)
            }
            Expression::Unary(operator, operand) => {
                let value = self.evaluate(operand, program, environment, span)?;
                match operator {
                    UnaryOperator::Negate => {
                        Ok(Value::Number(-numeric_value(value, "unary minus", span)?))
                    }
                }
            }
            Expression::Binary(left, BinaryOperator::And, right) => {
                let left = boolean_value(self.evaluate(left, program, environment, span)?, span)?;
                if !left {
                    Ok(Value::Boolean(false))
                } else {
                    Ok(Value::Boolean(boolean_value(
                        self.evaluate(right, program, environment, span)?,
                        span,
                    )?))
                }
            }
            Expression::Binary(left, BinaryOperator::Or, right) => {
                let left = boolean_value(self.evaluate(left, program, environment, span)?, span)?;
                if left {
                    Ok(Value::Boolean(true))
                } else {
                    Ok(Value::Boolean(boolean_value(
                        self.evaluate(right, program, environment, span)?,
                        span,
                    )?))
                }
            }
            Expression::Binary(left, operator, right) => {
                let left = self.evaluate(left, program, environment, span)?;
                let right = self.evaluate(right, program, environment, span)?;
                evaluate_binary(left, *operator, right, span)
            }
            Expression::Input(arguments) => {
                let mut prompt = String::new();
                for argument in arguments {
                    let value = self.evaluate(argument, program, environment, span)?;
                    write!(&mut prompt, "{value}").expect("writing to String cannot fail");
                }
                let answer = self
                    .host
                    .input(&prompt)
                    .map_err(|message| runtime_error(span, message))?;
                Ok(Value::Text(answer))
            }
            Expression::Call(name, arguments) => {
                self.call_function(name, arguments, program, environment, span)
            }
        }
    }

    pub(super) fn call_function(
        &mut self,
        name: &str,
        arguments: &[Expression],
        program: &Program,
        environment: &mut Environment,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        if self.call_depth >= 16 {
            return Err(runtime_error(
                span,
                "function call depth limit exceeded".to_owned(),
            ));
        }
        let function = environment
            .functions
            .get(name)
            .cloned()
            .ok_or_else(|| runtime_error(span, format!("undefined function `{name}`")))?;
        if function.parameters.len() != arguments.len() {
            return Err(runtime_error(
                span,
                format!(
                    "function `{name}` expects {} argument(s), received {}",
                    function.parameters.len(),
                    arguments.len()
                ),
            ));
        }
        let mut scope = HashMap::new();
        for (parameter, argument) in function.parameters.iter().zip(arguments) {
            scope.insert(
                parameter.clone(),
                self.evaluate(argument, program, environment, span)?,
            );
        }
        environment.scopes.push(scope);
        self.call_depth += 1;
        let result = self.execute_block(&function.body, program, environment);
        self.call_depth -= 1;
        environment.scopes.pop();
        match result? {
            Flow::Continue => Ok(Value::Text(String::new())),
            Flow::Return(Some(value)) => Ok(value),
            Flow::Return(None) => Ok(Value::Text(String::new())),
        }
    }
}

fn indexed_value(items: &[Value], index: i64, span: Span) -> Result<Value, RuntimeError> {
    let resolved = if index < 0 {
        items.len() as i64 + index
    } else {
        index
    };
    usize::try_from(resolved)
        .ok()
        .and_then(|index| items.get(index))
        .cloned()
        .ok_or_else(|| runtime_error(span, format!("list index {index} is out of range")))
}
