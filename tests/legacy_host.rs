use potoo_hedy_interpreter::{Host, Interpreter, Level, Turn, Vocabulary, parse};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Default)]
struct RecordingHost {
    inputs: VecDeque<String>,
    log: Rc<RefCell<Log>>,
}

#[derive(Default)]
struct Log {
    output: Vec<String>,
    sleeps: Vec<f64>,
    forwards: Vec<f64>,
    turns: Vec<Turn>,
}

impl Host for RecordingHost {
    fn input(&mut self, _: &str) -> Result<String, String> {
        self.inputs
            .pop_front()
            .ok_or_else(|| "unexpected input".into())
    }
    fn output(&mut self, text: &str) -> Result<(), String> {
        self.log.borrow_mut().output.push(text.into());
        Ok(())
    }
    fn sleep(&mut self, seconds: f64) -> Result<(), String> {
        self.log.borrow_mut().sleeps.push(seconds);
        Ok(())
    }
    fn turtle_forward(&mut self, steps: f64) -> Result<(), String> {
        self.log.borrow_mut().forwards.push(steps);
        Ok(())
    }
    fn turtle_turn(&mut self, turn: Turn) -> Result<(), String> {
        self.log.borrow_mut().turns.push(turn);
        Ok(())
    }
}

#[test]
fn legacy_unquoted_text_and_existing_names_are_distinguished() {
    for level in [Level::Eleven, Level::Twelve] {
        let source = "name is ask 'Name?'\nif name is Hedy\n  print 'yes'\nelse\n  print 'no'";
        let program = parse(source, level, &Vocabulary::english()).unwrap();
        let host = RecordingHost {
            inputs: ["Hedy".into()].into(),
            ..Default::default()
        };
        let log = host.log.clone();
        let mut interpreter = Interpreter::new(host);
        interpreter.run(&program).unwrap();
        assert_eq!(log.borrow().output, ["yes"]);
    }
    let program = parse("print(missing)", Level::Thirteen, &Vocabulary::english()).unwrap();
    assert!(
        Interpreter::new(RecordingHost::default())
            .run(&program)
            .is_err()
    );
}

#[test]
fn legacy_motion_and_sleep_evaluate_variables_and_directions() {
    let source =
        "seconds is ask 'Seconds?'\nsleep seconds\nforward seconds\nturn left\nturn right\nsleep";
    let program = parse(source, Level::Four, &Vocabulary::english()).unwrap();
    let host = RecordingHost {
        inputs: ["3".into()].into(),
        ..Default::default()
    };
    let log = host.log.clone();
    let mut interpreter = Interpreter::new(host);
    interpreter.run(&program).unwrap();
    assert_eq!(log.borrow().sleeps, [3.0, 1.0]);
    assert_eq!(log.borrow().forwards, [3.0]);
    assert!(matches!(
        log.borrow().turns.as_slice(),
        [Turn::Left, Turn::Right]
    ));
}
