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
