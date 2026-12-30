use super::*;

#[derive(Clone, Debug, PartialEq)]
enum ExprToken {
    Number(f64),
    Word(String),
    Text(String),
    Operator(String),
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
}

fn lex_expression(source: &str, span: Span) -> Result<Vec<ExprToken>, Diagnostic> {
    let mut tokens = Vec::new();
    let mut cursor = 0;
    while cursor < source.len() {
        let character = source[cursor..]
            .chars()
            .next()
            .expect("cursor is on a UTF-8 boundary");
        if character.is_whitespace() {
            cursor += character.len_utf8();
            continue;
        }
        if is_quote_open(character) {
            let quote = character;
            cursor += quote.len_utf8();
            let mut value = String::new();
            let mut closed = false;
            while cursor < source.len() {
                let current = source[cursor..]
                    .chars()
                    .next()
                    .expect("cursor is on a UTF-8 boundary");
                cursor += current.len_utf8();
                if is_quote_close(quote, current) {
                    closed = true;
                    break;
                }
                if current == '\\' && cursor < source.len() {
                    let escaped = source[cursor..]
                        .chars()
                        .next()
                        .expect("cursor is on a UTF-8 boundary");
                    value.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        other => other,
                    });
                    cursor += escaped.len_utf8();
                } else {
                    value.push(current);
                }
            }
            if !closed {
                return Err(Diagnostic {
                    span,
                    message: "unterminated string literal".to_owned(),
                });
            }
            tokens.push(ExprToken::Text(value));
            continue;
        }
        if character.is_ascii_digit() {
            let start = cursor;
            cursor += character.len_utf8();
            while cursor < source.len() {
                let current = source[cursor..]
                    .chars()
                    .next()
                    .expect("cursor is on a UTF-8 boundary");
                if current.is_ascii_digit() || current == '.' {
                    cursor += current.len_utf8();
                } else {
                    break;
                }
            }
            let number = source[start..cursor]
                .parse::<f64>()
                .map_err(|_| Diagnostic {
                    span,
                    message: format!("invalid number `{}`", &source[start..cursor]),
                })?;
            if !number.is_finite() {
                return Err(Diagnostic {
                    span,
                    message: "number must be finite".to_owned(),
                });
            }
            tokens.push(ExprToken::Number(number));
            continue;
        }
        if character.is_alphabetic() || character == '_' {
            let start = cursor;
            cursor += character.len_utf8();
            while cursor < source.len() {
                let current = source[cursor..]
                    .chars()
                    .next()
                    .expect("cursor is on a UTF-8 boundary");
                if current.is_alphanumeric() || current == '_' {
                    cursor += current.len_utf8();
                } else {
                    break;
                }
            }
            tokens.push(ExprToken::Word(source[start..cursor].to_owned()));
            continue;
        }
        let rest = &source[cursor..];
        let (token, length) = if let Some((operator, length)) = ["==", "!=", "<=", ">="]
            .iter()
            .find_map(|op| rest.starts_with(op).then_some((*op, op.len())))
        {
            (ExprToken::Operator(operator.to_owned()), length)
        } else {
            match character {
                '(' => (ExprToken::LeftParen, 1),
                ')' => (ExprToken::RightParen, 1),
                '[' => (ExprToken::LeftBracket, 1),
                ']' => (ExprToken::RightBracket, 1),
                ',' | '،' | '，' | '、' => (ExprToken::Comma, character.len_utf8()),
                '+' | '-' | '*' | '/' | '<' | '>' | '=' => {
                    (ExprToken::Operator(character.to_string()), 1)
                }
                _ => {
                    return Err(Diagnostic {
                        span,
                        message: format!("unexpected character `{character}` in expression"),
                    });
                }
            }
        };
        tokens.push(token);
        cursor += length;
    }
    Ok(tokens)
}

const MAX_EXPRESSION_DEPTH: usize = 48;

fn expression_depth_exceeds(root: &Expression) -> bool {
    let mut pending = vec![(root, 1)];
    while let Some((expression, depth)) = pending.pop() {
        if depth > MAX_EXPRESSION_DEPTH {
            return true;
        }
        match expression {
            Expression::List(items)
            | Expression::Concatenate(items)
            | Expression::Input(items)
            | Expression::Call(_, items) => {
                pending.extend(items.iter().map(|item| (item, depth + 1)));
            }
            Expression::RandomList(value) | Expression::Unary(_, value) => {
                pending.push((value, depth + 1));
            }
            Expression::Index(left, right) | Expression::Binary(left, _, right) => {
                pending.push((left, depth + 1));
                pending.push((right, depth + 1));
            }
            _ => {}
        }
    }
    false
}

struct ExpressionParser<'a> {
    tokens: Vec<ExprToken>,
    cursor: usize,
    nesting: usize,
    level: Level,
    vocabulary: &'a Vocabulary,
    span: Span,
}

impl ExpressionParser<'_> {
    fn depth_error(&self) -> Diagnostic {
        Diagnostic {
            span: self.span,
            message: "expression nesting limit exceeded".to_owned(),
        }
    }

    fn checked_expression(&self, expression: Expression) -> Result<Expression, Diagnostic> {
        if expression_depth_exceeds(&expression) {
            Err(self.depth_error())
        } else {
            Ok(expression)
        }
    }

    fn parse(&mut self) -> Result<Expression, Diagnostic> {
        let expression = self.parse_binary(0)?;
        if self.cursor != self.tokens.len() {
            return Err(Diagnostic {
                span: self.span,
                message: "unexpected token after expression".to_owned(),
            });
        }
        Ok(expression)
    }

    fn parse_binary(&mut self, minimum_precedence: u8) -> Result<Expression, Diagnostic> {
        if self.nesting >= MAX_EXPRESSION_DEPTH {
            return Err(self.depth_error());
        }
        self.nesting += 1;
        let result = self.parse_binary_inner(minimum_precedence);
        self.nesting -= 1;
        result
    }

    fn parse_binary_inner(&mut self, minimum_precedence: u8) -> Result<Expression, Diagnostic> {
        let mut left = self.parse_unary()?;
        loop {
            let Some((operator, precedence, consumed)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum_precedence {
                break;
            }
            self.cursor += consumed;
            if matches!(self.tokens.get(self.cursor), Some(ExprToken::Operator(op)) if op == "+" || op == "-")
            {
                return Err(Diagnostic { span: self.span, message: "parenthesize a signed operand after a binary operator, for example 3 + (-2)".to_owned() });
            }
            let right = self.parse_binary(precedence + 1)?;
            left = self.checked_expression(Expression::Binary(
                Box::new(left),
                operator,
                Box::new(right),
            ))?;
        }
        self.checked_expression(left)
    }

    fn binary_operator(&self) -> Option<(BinaryOperator, u8, usize)> {
        match self.tokens.get(self.cursor)? {
            ExprToken::Operator(op) => {
                let required_level = match op.as_str() {
                    "==" | "!=" | "<" | "<=" | ">" | ">=" => Level::Thirteen,
                    "=" => Level::Seven,
                    "+" | "-" | "*" | "/" => Level::Seven,
                    _ => return None,
                };
                if self.level < required_level {
                    return None;
                }
                Some(match op.as_str() {
                    "==" | "=" => (BinaryOperator::Equal, 3, 1),
                    "!=" => (BinaryOperator::NotEqual, 3, 1),
                    "<" => (BinaryOperator::Less, 3, 1),
                    "<=" => (BinaryOperator::LessEqual, 3, 1),
                    ">" => (BinaryOperator::Greater, 3, 1),
                    ">=" => (BinaryOperator::GreaterEqual, 3, 1),
                    "+" => (BinaryOperator::Add, 4, 1),
                    "-" => (BinaryOperator::Subtract, 4, 1),
                    "*" => (BinaryOperator::Multiply, 5, 1),
                    "/" => (BinaryOperator::Divide, 5, 1),
                    _ => return None,
                })
            }
            ExprToken::Word(word) if word == &self.vocabulary.is => {
                Some((BinaryOperator::Equal, 3, 1))
            }
            ExprToken::Word(word) if word == &self.vocabulary.and && self.level >= Level::Ten => {
                Some((BinaryOperator::And, 2, 1))
            }
            ExprToken::Word(word) if word == &self.vocabulary.or && self.level >= Level::Ten => {
                Some((BinaryOperator::Or, 1, 1))
            }
            ExprToken::Word(word)
                if word == &self.vocabulary.in_word
                    && (self.level <= Level::Twelve || self.level >= Level::Fourteen)
                    && self.level >= Level::Five =>
            {
                Some((BinaryOperator::In, 3, 1))
            }
            ExprToken::Word(word)
                if word == &self.vocabulary.not
                    && self.level >= Level::Six
                    && (self.level <= Level::Twelve || self.level >= Level::Fourteen)
                    && matches!(self.tokens.get(self.cursor + 1), Some(ExprToken::Word(next)) if next == &self.vocabulary.in_word) =>
            {
                Some((BinaryOperator::NotIn, 3, 2))
            }
            _ => None,
        }
    }

    fn parse_unary(&mut self) -> Result<Expression, Diagnostic> {
        let mut negations = 0;
        while matches!(self.tokens.get(self.cursor), Some(ExprToken::Operator(operator)) if operator == "-")
        {
            negations += 1;
            if negations >= MAX_EXPRESSION_DEPTH {
                return Err(self.depth_error());
            }
            self.cursor += 1;
        }
        let mut expression = self.parse_postfix()?;
        for _ in 0..negations {
            expression = self.checked_expression(Expression::Unary(
                UnaryOperator::Negate,
                Box::new(expression),
            ))?;
        }
        Ok(expression)
    }

    fn parse_postfix(&mut self) -> Result<Expression, Diagnostic> {
        let mut expression = self.parse_primary()?;
        loop {
            if matches!(self.tokens.get(self.cursor), Some(ExprToken::Word(word)) if word == &self.vocabulary.at)
                && self.level <= Level::Twelve
                && matches!(self.tokens.get(self.cursor + 1), Some(ExprToken::Word(word)) if word == &self.vocabulary.random)
            {
                self.cursor += 2;
                expression =
                    self.checked_expression(Expression::RandomList(Box::new(expression)))?;
            } else if self.tokens.get(self.cursor) == Some(&ExprToken::LeftBracket) {
                if self.level < Level::Fourteen {
                    return Err(Diagnostic {
                        span: self.span,
                        message: "bracket list access is introduced at Hedy level 14".to_owned(),
                    });
                }
                self.cursor += 1;
                let index = if matches!(self.tokens.get(self.cursor), Some(ExprToken::Word(word)) if word == &self.vocabulary.random)
                {
                    self.cursor += 1;
                    Expression::Name(self.vocabulary.random.clone())
                } else {
                    self.parse_binary(0)?
                };
                if self.tokens.get(self.cursor) != Some(&ExprToken::RightBracket) {
                    return Err(Diagnostic {
                        span: self.span,
                        message: "missing `]` after list index".to_owned(),
                    });
                }
                self.cursor += 1;
                if matches!(&index, Expression::Name(name) if name == &self.vocabulary.random) {
                    expression =
                        self.checked_expression(Expression::RandomList(Box::new(expression)))?;
                } else {
                    expression = self.checked_expression(Expression::Index(
                        Box::new(expression),
                        Box::new(index),
                    ))?;
                }
            } else {
                break;
            }
        }
        Ok(expression)
    }

    fn parse_primary(&mut self) -> Result<Expression, Diagnostic> {
        let token = self
            .tokens
            .get(self.cursor)
            .cloned()
            .ok_or_else(|| Diagnostic {
                span: self.span,
                message: "expected an expression".to_owned(),
            })?;
        self.cursor += 1;
        match token {
            ExprToken::Number(number) => Ok(Expression::Literal(Value::Number(number))),
            ExprToken::Text(text) => Ok(Expression::Literal(Value::Text(text))),
            ExprToken::Word(word) if word.eq_ignore_ascii_case("true") => {
                Ok(Expression::Literal(Value::Boolean(true)))
            }
            ExprToken::Word(word) if word.eq_ignore_ascii_case("false") => {
                Ok(Expression::Literal(Value::Boolean(false)))
            }
            ExprToken::Word(word) => {
                if self.tokens.get(self.cursor) == Some(&ExprToken::LeftParen) {
                    self.cursor += 1;
                    let arguments = self.parse_arguments()?;
                    if word == self.vocabulary.input {
                        if self.level < Level::Thirteen {
                            return Err(Diagnostic {
                                span: self.span,
                                message: "input() is introduced at Hedy level 13".to_owned(),
                            });
                        }
                        return Ok(Expression::Input(arguments));
                    }
                    if word == self.vocabulary.range {
                        return Err(Diagnostic {
                            span: self.span,
                            message: "range is valid only in a for loop".to_owned(),
                        });
                    }
                    if self.level < Level::Fifteen {
                        return Err(Diagnostic {
                            span: self.span,
                            message:
                                "function calls with parentheses are introduced at Hedy level 15"
                                    .to_owned(),
                        });
                    }
                    return Ok(Expression::Call(word, arguments));
                }
                Ok(Expression::Name(word))
            }
            ExprToken::LeftParen => {
                let expression = self.parse_binary(0)?;
                if self.tokens.get(self.cursor) != Some(&ExprToken::RightParen) {
                    return Err(Diagnostic {
                        span: self.span,
                        message: "missing `)` in expression".to_owned(),
                    });
                }
                self.cursor += 1;
                Ok(expression)
            }
            ExprToken::LeftBracket => {
                if self.level < Level::Fourteen {
                    return Err(Diagnostic {
                        span: self.span,
                        message: "bracket lists are introduced at Hedy level 14".to_owned(),
                    });
                }
                let items = self.parse_arguments_until(ExprToken::RightBracket)?;
                if items.iter().any(|item| {
                    !matches!(item, Expression::Literal(Value::Text(_) | Value::Number(_)))
                        && !matches!(
                            item,
                            Expression::Unary(
                                UnaryOperator::Negate,
                                operand
                            ) if matches!(operand.as_ref(), Expression::Literal(Value::Number(_)))
                        )
                }) {
                    return Err(Diagnostic {
                        span: self.span,
                        message: "list literals contain quoted text or numeric values".to_owned(),
                    });
                }
                Ok(Expression::List(items))
            }
            _ => Err(Diagnostic {
                span: self.span,
                message: "expected a number, word, string, or parenthesized expression".to_owned(),
            }),
        }
    }

    fn parse_arguments(&mut self) -> Result<Vec<Expression>, Diagnostic> {
        self.parse_arguments_until(ExprToken::RightParen)
    }

    fn parse_arguments_until(
        &mut self,
        terminator: ExprToken,
    ) -> Result<Vec<Expression>, Diagnostic> {
        let mut arguments = Vec::new();
        if self.tokens.get(self.cursor) == Some(&terminator) {
            self.cursor += 1;
            return Ok(arguments);
        }
        loop {
            arguments.push(self.parse_binary(0)?);
            match self.tokens.get(self.cursor) {
                Some(ExprToken::Comma) => self.cursor += 1,
                Some(token) if *token == terminator => {
                    self.cursor += 1;
                    break;
                }
                _ => {
                    return Err(Diagnostic {
                        span: self.span,
                        message: "expected `,` or closing delimiter".to_owned(),
                    });
                }
            }
        }
        Ok(arguments)
    }
}

pub(super) fn parse_expression(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Expression, Diagnostic> {
    let tokens = lex_expression(source, span)?;
    ExpressionParser {
        tokens,
        cursor: 0,
        nesting: 0,
        level,
        vocabulary,
        span,
    }
    .parse()
}

pub(super) fn parse_condition(
    source: &str,
    level: Level,
    vocabulary: &Vocabulary,
    span: Span,
) -> Result<Expression, Diagnostic> {
    if source.trim().is_empty() {
        return Err(Diagnostic {
            span,
            message: "condition is empty".to_owned(),
        });
    }
    parse_expression(
        source.trim().trim_end_matches(':').trim(),
        level,
        vocabulary,
        span,
    )
}
