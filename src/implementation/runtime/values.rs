use super::*;

impl Value {
    pub(super) fn as_boolean(&self) -> Result<bool, String> {
        match self {
            Self::Boolean(value) => Ok(*value),
            _ => Err(format!("expected a boolean, found `{self}`")),
        }
    }
}

pub(super) fn runtime_error(span: Span, message: String) -> RuntimeError {
    RuntimeError { span, message }
}

pub(super) fn boolean_value(value: Value, span: Span) -> Result<bool, RuntimeError> {
    value
        .as_boolean()
        .map_err(|message| runtime_error(span, message))
}

pub(super) fn numeric_value(value: Value, context: &str, span: Span) -> Result<f64, RuntimeError> {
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

pub(super) fn integer_value(value: Value, context: &str, span: Span) -> Result<i64, RuntimeError> {
    let number = numeric_value(value, context, span)?;
    if number.fract() != 0.0 || number < i64::MIN as f64 || number > i64::MAX as f64 {
        return Err(runtime_error(span, format!("{context} must be an integer")));
    }
    Ok(number as i64)
}

pub(super) fn evaluate_binary(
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

pub(super) fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Text(right)) | (Value::Text(right), Value::Number(left)) => {
            right.parse::<f64>().is_ok_and(|right| *left == right)
        }
        _ => left == right,
    }
}

pub(super) fn compare_values(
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

pub(super) fn read_identifier(source: &str, cursor: usize) -> Option<(&str, usize)> {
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
