use std::fmt::Write as _;

pub struct Execution {
    pub variables: HashMap<String, Value>,
    pub last_answer: Option<String>,
    pub executed_statements: usize,
}

#[derive(Clone)]
struct Function {
    parameters: Vec<String>,
    body: Vec<Statement>,
}

#[derive(Default)]
struct Environment {
    variables: HashMap<String, Value>,
    scopes: Vec<HashMap<String, Value>>,
    functions: HashMap<String, Function>,
    last_answer: Option<String>,
    executed_statements: usize,
}

impl Environment {
    fn get(&self, name: &str) -> Option<&Value> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .or_else(|| self.variables.get(name))
    }

    fn get_mut(&mut self, name: &str) -> Option<&mut Value> {
        if let Some(scope) = self
            .scopes
            .iter_mut()
            .rev()
            .find(|scope| scope.contains_key(name))
        {
            scope.get_mut(name)
        } else {
            self.variables.get_mut(name)
        }
    }

    fn set(&mut self, name: String, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        } else {
            self.variables.insert(name, value);
        }
    }
}

enum Flow {
    Continue,
    Return(Option<Value>),
}

pub struct Interpreter<H> {
    host: H,
    statement_limit: usize,
    call_depth: usize,
}

impl<H: Host> Interpreter<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            statement_limit: 1_000_000,
            call_depth: 0,
        }
    }

    /// Set an execution limit for loops and recursive calls.
    pub fn with_statement_limit(mut self, limit: usize) -> Self {
        self.statement_limit = limit;
        self
    }

    pub fn run(&mut self, program: &Program) -> Result<Execution, RuntimeError> {
        let mut environment = Environment::default();
        match self.execute_block(&program.statements, program, &mut environment)? {
            Flow::Continue => {}
            Flow::Return(_) => {
                return Err(runtime_error(
                    Span::default(),
                    "return can only be used inside a function".to_owned(),
                ));
            }
        }
        Ok(Execution {
            variables: environment.variables,
            last_answer: environment.last_answer,
            executed_statements: environment.executed_statements,
        })
    }

    fn execute_block(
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
                    Function {
                        parameters: parameters.clone(),
                        body: body.clone(),
                    },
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

    fn execute_statement(
        &mut self,
        statement: &Statement,
        program: &Program,
        environment: &mut Environment,
    ) -> Result<Flow, RuntimeError> {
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
                    if index > 0 {
                        text.push(' ');
                    }
                    let value = self.evaluate(expression, program, environment, span)?;
                    write!(&mut text, "{value}").expect("writing to String cannot fail");
                }
                self.host
                    .output(&text)
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::Ask { target, prompt } => {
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
            }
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
            StatementKind::Echo(prefix) => {
                let answer = environment.last_answer.as_deref().ok_or_else(|| {
                    runtime_error(span, "echo is used before any ask command".to_owned())
                })?;
                let text = format!("{prefix} {answer}");
                self.host
                    .output(&text)
                    .map_err(|message| runtime_error(span, message))?;
            }
            StatementKind::AssignExpression { name, expression } => {
                let value = self.evaluate(expression, program, environment, span)?;
                environment.set(name.clone(), value);
            }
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
                return self.execute_block(otherwise, program, environment);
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
                    return self.execute_block(body, program, environment);
                }
                return self.execute_block(otherwise, program, environment);
            }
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
                    match self.execute_block(body, program, environment)? {
                        Flow::Continue => {}
                        returned @ Flow::Return(_) => return Ok(returned),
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
                    match self.execute_block(body, program, environment)? {
                        Flow::Continue => {}
                        returned @ Flow::Return(_) => return Ok(returned),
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
                    match self.execute_block(body, program, environment)? {
                        Flow::Continue => {}
                        returned @ Flow::Return(_) => return Ok(returned),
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
                match self.execute_block(body, program, environment)? {
                    Flow::Continue => {}
                    returned @ Flow::Return(_) => return Ok(returned),
                }
            },
            StatementKind::Define { .. } => {}
            StatementKind::Call { name, arguments } => {
                let _ = self.call_function(name, arguments, program, environment, span)?;
            }
            StatementKind::Return(expression) => {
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
                return Ok(Flow::Return(value));
            }
        }
        Ok(Flow::Continue)
    }

    fn render_parts(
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
                    Some(value) => result.push_str(&value.to_string()),
                    None => {
                        return Err(runtime_error(span, format!("undefined variable `{name}`")));
                    }
                },
                Part::RandomList(name) => {
                    let Some(Value::List(items)) = environment.get(name).cloned() else {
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
                    let index = self
                        .host
                        .random_index(items.len())
                        .map_err(|message| runtime_error(span, message))?;
                    let item = items.get(index).ok_or_else(|| {
                        runtime_error(
                            span,
                            "host returned an invalid random list index".to_owned(),
                        )
                    })?;
                    result.push_str(&item.to_string());
                }
            }
        }
        Ok(result)
    }

    fn render_template(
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
                                let Some(Value::List(items)) = environment.get(word).cloned()
                                else {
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
                                let index = self
                                    .host
                                    .random_index(items.len())
                                    .map_err(|message| runtime_error(span, message))?;
                                let item = items.get(index).ok_or_else(|| {
                                    runtime_error(
                                        span,
                                        "host returned an invalid random list index".to_owned(),
                                    )
                                })?;
                                result.push_str(&item.to_string());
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
                        Some(value) => result.push_str(&value.to_string()),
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

    fn evaluate(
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
                    text.push_str(
                        &self
                            .evaluate(expression, program, environment, span)?
                            .to_string(),
                    );
                }
                Ok(Value::Text(text))
            }
            Expression::Name(name) => match environment.get(name) {
                Some(value) => Ok(value.clone()),
                None if program.level < Level::Twelve => Ok(Value::Text(name.clone())),
                None => Err(runtime_error(span, format!("undefined variable `{name}`"))),
            },
            Expression::RandomList(list_expression) => {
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
                let index = self
                    .host
                    .random_index(items.len())
                    .map_err(|message| runtime_error(span, message))?;
                items.get(index).cloned().ok_or_else(|| {
                    runtime_error(
                        span,
                        "host returned an invalid random list index".to_owned(),
                    )
                })
            }
            Expression::Index(list_expression, index_expression) => {
                let value = self.evaluate(list_expression, program, environment, span)?;
                let index = integer_value(
                    self.evaluate(index_expression, program, environment, span)?,
                    "list index",
                    span,
                )?;
                let Value::List(items) = value else {
                    return Err(runtime_error(span, "indexing requires a list".to_owned()));
                };
                let resolved = if index < 0 {
                    items.len() as i64 + index
                } else {
                    index
                };
                usize::try_from(resolved)
                    .ok()
                    .and_then(|index| items.get(index))
                    .cloned()
                    .ok_or_else(|| {
                        runtime_error(span, format!("list index {index} is out of range"))
                    })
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
                    prompt.push_str(
                        &self
                            .evaluate(argument, program, environment, span)?
                            .to_string(),
                    );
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

    fn call_function(
        &mut self,
        name: &str,
        arguments: &[Expression],
        program: &Program,
        environment: &mut Environment,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        if self.call_depth >= 256 {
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

impl Value {
    fn as_boolean(&self) -> Result<bool, String> {
        match self {
            Self::Boolean(value) => Ok(*value),
            _ => Err(format!("expected a boolean, found `{self}`")),
        }
    }
}

fn runtime_error(span: Span, message: String) -> RuntimeError {
    RuntimeError { span, message }
}

fn boolean_value(value: Value, span: Span) -> Result<bool, RuntimeError> {
    value
        .as_boolean()
        .map_err(|message| runtime_error(span, message))
}

fn numeric_value(value: Value, context: &str, span: Span) -> Result<f64, RuntimeError> {
    let number = match value {
        Value::Number(number) => number,
        Value::Text(text) => text.parse::<f64>().map_err(|_| {
            runtime_error(span, format!("{context} requires a number, found `{text}`"))
        })?,
        other => {
            return Err(runtime_error(
                span,
                format!("{context} requires a number, found `{other}`"),
            ));
        }
    };
    if number.is_finite() {
        Ok(number)
    } else {
        Err(runtime_error(
            span,
            format!("{context} produced a non-finite number"),
        ))
    }
}

fn integer_value(value: Value, context: &str, span: Span) -> Result<i64, RuntimeError> {
    let number = numeric_value(value, context, span)?;
    if number.fract() != 0.0 || number < i64::MIN as f64 || number > i64::MAX as f64 {
        return Err(runtime_error(span, format!("{context} must be an integer")));
    }
    Ok(number as i64)
}

fn evaluate_binary(
    left: Value,
    operator: BinaryOperator,
    right: Value,
    span: Span,
) -> Result<Value, RuntimeError> {
    let value = match operator {
        BinaryOperator::Add => match (&left, &right) {
            (Value::Text(left), Value::Text(right)) => {
                match (left.parse::<f64>(), right.parse::<f64>()) {
                    (Ok(left), Ok(right)) => Value::Number(left + right),
                    _ => Value::Text(format!("{left}{right}")),
                }
            }
            (Value::Number(_), _) | (_, Value::Number(_)) => Value::Number(
                numeric_value(left, "addition", span)? + numeric_value(right, "addition", span)?,
            ),
            _ => Value::Text(format!("{left}{right}")),
        },
        BinaryOperator::Subtract => Value::Number(
            numeric_value(left, "subtraction", span)? - numeric_value(right, "subtraction", span)?,
        ),
        BinaryOperator::Multiply => Value::Number(
            numeric_value(left, "multiplication", span)?
                * numeric_value(right, "multiplication", span)?,
        ),
        BinaryOperator::Divide => {
            let divisor = numeric_value(right, "division", span)?;
            if divisor == 0.0 {
                return Err(runtime_error(span, "division by zero".to_owned()));
            }
            Value::Number(numeric_value(left, "division", span)? / divisor)
        }
        BinaryOperator::Equal | BinaryOperator::NotEqual => {
            let equal = values_equal(&left, &right);
            Value::Boolean(if matches!(operator, BinaryOperator::Equal) {
                equal
            } else {
                !equal
            })
        }
        BinaryOperator::Less
        | BinaryOperator::LessEqual
        | BinaryOperator::Greater
        | BinaryOperator::GreaterEqual => {
            let ordering = compare_values(&left, &right, span)?;
            Value::Boolean(match operator {
                BinaryOperator::Less => ordering.is_lt(),
                BinaryOperator::LessEqual => !ordering.is_gt(),
                BinaryOperator::Greater => ordering.is_gt(),
                BinaryOperator::GreaterEqual => !ordering.is_lt(),
                _ => unreachable!(),
            })
        }
        BinaryOperator::In | BinaryOperator::NotIn => {
            let Value::List(items) = right else {
                return Err(runtime_error(
                    span,
                    "`in` requires a list on the right".to_owned(),
                ));
            };
            let contains = items.iter().any(|item| values_equal(&left, item));
            Value::Boolean(if matches!(operator, BinaryOperator::In) {
                contains
            } else {
                !contains
            })
        }
        BinaryOperator::And | BinaryOperator::Or => {
            unreachable!("short-circuit operators are handled before this function")
        }
    };
    if matches!(value, Value::Number(number) if !number.is_finite()) {
        return Err(runtime_error(
            span,
            "arithmetic produced a non-finite number".to_owned(),
        ));
    }
    Ok(value)
}

fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Text(right)) | (Value::Text(right), Value::Number(left)) => {
            right.parse::<f64>().is_ok_and(|right| *left == right)
        }
        _ => left == right,
    }
}

fn compare_values(
    left: &Value,
    right: &Value,
    span: Span,
) -> Result<std::cmp::Ordering, RuntimeError> {
    match (left, right) {
        (Value::Text(left), Value::Text(right)) => {
            match (left.parse::<f64>(), right.parse::<f64>()) {
                (Ok(left), Ok(right)) => left
                    .partial_cmp(&right)
                    .ok_or_else(|| runtime_error(span, "values cannot be compared".to_owned())),
                _ => Ok(left.cmp(right)),
            }
        }
        (Value::Boolean(left), Value::Boolean(right)) => Ok(left.cmp(right)),
        _ => {
            let left = numeric_value(left.clone(), "comparison", span)?;
            let right = numeric_value(right.clone(), "comparison", span)?;
            left.partial_cmp(&right)
                .ok_or_else(|| runtime_error(span, "values cannot be compared".to_owned()))
        }
    }
}

fn read_identifier(source: &str, cursor: usize) -> Option<(&str, usize)> {
    if cursor >= source.len() {
        return None;
    }
    let first = source[cursor..].chars().next()?;
    if !(first.is_alphabetic() || first == '_') {
        return None;
    }
    let mut end = cursor + first.len_utf8();
    while end < source.len() {
        let character = source[end..].chars().next()?;
        if !character.is_alphanumeric() && character != '_' {
            break;
        }
        end += character.len_utf8();
    }
    Some((&source[cursor..end], end))
}
