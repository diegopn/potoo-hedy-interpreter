use potoo_hedy_interpreter::{Host, Interpreter, Level, Vocabulary, parse};

struct SilentHost;
impl Host for SilentHost {
    fn input(&mut self, _: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn output(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn recursive_execution_reports_a_limit_on_a_small_stack() {
    const CHILD: &str = "HEDY_RECURSION_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "recursive_execution_reports_a_limit_on_a_small_stack",
            ])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success(), "recursive execution terminated the host");
        return;
    }
    std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            let nested = format!(
                "def f():\n  return {}f(){}\nanswer = f()",
                "1 + (".repeat(20),
                ")".repeat(20)
            );
            for source in [
                "def f():\n  return f()\nanswer = f()",
                "def f(n):\n  if n > 0:\n    return 1 + f(n - 1)\n  return 0\nanswer = f(1000)",
                "def f():\n  if f():\n    return 1\n  return 0\nanswer = f()",
                &nested,
            ] {
                let program = parse(source, Level::Sixteen, &Vocabulary::english()).unwrap();
                let error = Interpreter::new(SilentHost)
                    .run(&program)
                    .err()
                    .expect("recursion should fail");
                assert!(error.message.contains("depth"), "{error}");
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn integer_conversion_rejects_the_rounded_upper_bound() {
    let program = parse(
        "for i in range(9223372036854775808, 9223372036854775808):\n  print(i)",
        Level::Sixteen,
        &Vocabulary::english(),
    )
    .unwrap();
    let error = Interpreter::new(SilentHost)
        .run(&program)
        .err()
        .expect("out-of-range integer must fail");
    assert!(error.message.contains("integer"), "{error}");
}
