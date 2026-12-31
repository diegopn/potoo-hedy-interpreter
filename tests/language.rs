use std::cell::RefCell;
use std::rc::Rc;

use potoo_hedy_interpreter::{Host, Interpreter, Level, Value, Vocabulary, parse};

struct TestHost {
    output: Rc<RefCell<Vec<String>>>,
}

impl Default for TestHost {
    fn default() -> Self {
        Self {
            output: Rc::default(),
        }
    }
}

impl Host for TestHost {
    fn input(&mut self, _prompt: &str) -> Result<String, String> {
        Ok(String::new())
    }

    fn output(&mut self, text: &str) -> Result<(), String> {
        self.output.borrow_mut().push(text.to_owned());
        Ok(())
    }

    fn random_index(&mut self, length: usize) -> Result<usize, String> {
        Ok(length.saturating_sub(1))
    }
}

#[test]
fn public_api_parses_level_fourteen_range_iteration() {
    parse(
        "for i in range(0, 3):\n  print(i)",
        Level::Fourteen,
        &Vocabulary::english(),
    )
    .expect("level-14 range loop should parse");
}

#[test]
fn level_fifteen_function_calls_reuse_the_definition_without_changing_results() {
    let program = parse(
        "def double(n):\n  return n * 2\nfor i in range(0, 4):\n  result = double(i)",
        Level::Fifteen,
        &Vocabulary::english(),
    )
    .expect("function loop should parse");
    let execution = Interpreter::new(TestHost::default())
        .run(&program)
        .expect("function loop should run");

    assert_eq!(execution.variables.get("result"), Some(&Value::Number(6.0)));
}

#[test]
fn recursive_function_calls_keep_each_parameter_scope() {
    let program = parse(
        "def factorial(n):\n  if n == 0:\n    return 1\n  return n * factorial(n - 1)\nanswer = factorial(6)",
        Level::Fifteen,
        &Vocabulary::english(),
    )
    .expect("recursive function should parse");
    let execution = Interpreter::new(TestHost::default())
        .run(&program)
        .expect("recursive function should run");

    assert_eq!(
        execution.variables.get("answer"),
        Some(&Value::Number(720.0))
    );
}

#[test]
fn random_list_expression_selects_without_changing_the_list() {
    let program = parse(
        "items = [\"one\", \"two\", \"three\"]\nselected = items[random]\nprint(selected)",
        Level::Fifteen,
        &Vocabulary::english(),
    )
    .expect("random list expression should parse");
    let mut interpreter = Interpreter::new(TestHost::default());
    let execution = interpreter
        .run(&program)
        .expect("random list expression should run");

    assert_eq!(
        execution.variables.get("selected"),
        Some(&Value::Text("three".to_owned()))
    );
}

#[test]
fn list_indices_preserve_values_and_evaluation_errors() {
    let program = parse(
        "items = [\"one\", \"two\"]\nindex = 1\nselected = items[index]\nfirst = items[0]\ndef choose():\n  return 0\nfrom_call = items[choose()]",
        Level::Fifteen,
        &Vocabulary::english(),
    )
    .expect("list indexing should parse");
    let execution = Interpreter::new(TestHost::default())
        .run(&program)
        .expect("list indexing should run");
    assert_eq!(
        execution.variables.get("selected"),
        Some(&Value::Text("two".into()))
    );
    assert_eq!(
        execution.variables.get("first"),
        Some(&Value::Text("one".into()))
    );
    assert_eq!(
        execution.variables.get("from_call"),
        Some(&Value::Text("one".into()))
    );
    assert_eq!(
        execution.variables.get("items"),
        Some(&Value::List(vec![
            Value::Text("one".into()),
            Value::Text("two".into())
        ]))
    );
    let program = parse(
        "value = 4\ndef fail():\n  return 1 / 0\nresult = value[fail()]",
        Level::Fifteen,
        &Vocabulary::english(),
    )
    .expect("index expression should parse");
    let error = Interpreter::new(TestHost::default())
        .run(&program)
        .err()
        .unwrap();
    assert_eq!(error.message, "division by zero");
}

#[test]
fn legacy_random_list_printing_keeps_its_selection_behavior() {
    let program = parse(
        "items is one, two, three\nprint items at random",
        Level::Three,
        &Vocabulary::english(),
    )
    .expect("legacy random-list statement should parse");
    let host = TestHost::default();
    let output = Rc::clone(&host.output);
    let mut interpreter = Interpreter::new(host);
    interpreter
        .run(&program)
        .expect("legacy random-list statement should run");

    assert_eq!(output.borrow().as_slice(), ["three"]);
}

#[test]
fn functions_cannot_read_a_callers_local_variables() {
    let program = parse(
        "def read():\n  return secret\ndef caller(secret):\n  return read()\nanswer = caller(42)",
        Level::Sixteen,
        &Vocabulary::english(),
    )
    .unwrap();
    let error = Interpreter::new(TestHost::default())
        .run(&program)
        .err()
        .expect("caller locals are not visible");
    assert!(error.message.contains("undefined variable"));
    let program = parse(
        "secret = 5\ndef read():\n  return secret\ndef caller(secret):\n  return read()\nanswer = caller(42)",
        Level::Sixteen,
        &Vocabulary::english(),
    ).unwrap();
    let execution = Interpreter::new(TestHost::default()).run(&program).unwrap();
    assert_eq!(execution.variables.get("answer"), Some(&Value::Number(5.0)));
}

#[test]
fn custom_return_word_does_not_match_identifier_prefixes() {
    let mut vocabulary = Vocabulary::english();
    vocabulary.return_word = "retour".to_owned();
    let program = parse(
        "def answer():\n  retour 42\nretourner = answer()",
        Level::Fifteen,
        &vocabulary,
    )
    .unwrap();
    let execution = Interpreter::new(TestHost::default()).run(&program).unwrap();
    assert_eq!(
        execution.variables.get("retourner"),
        Some(&Value::Number(42.0))
    );
}

#[test]
fn indentation_rejects_tabs_even_on_comment_lines() {
    let errors = parse(
        " \t# comment\nrepeat 1 times\n  print 'ok'\n",
        Level::Nine,
        &Vocabulary::english(),
    )
    .unwrap_err();
    assert!(
        errors
            .iter()
            .any(|error| { error.span.line == 1 && error.message.contains("tabs cannot be used") })
    );
}

#[test]
fn duplicate_parameters_are_rejected_after_a_large_parameter_list() {
    let parameters = (0..2_000)
        .map(|index| format!("v{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let vocabulary = Vocabulary::english();
    let source = format!("def test({parameters}):\n  return 1");
    assert!(parse(&source, Level::Fifteen, &vocabulary).is_ok());
    let duplicate = format!("def test({parameters}, v0):\n  return 1");
    let errors = parse(&duplicate, Level::Fifteen, &vocabulary).unwrap_err();
    assert!(
        errors[0]
            .message
            .contains("invalid function or parameter name")
    );
}
