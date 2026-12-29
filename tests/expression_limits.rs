use potoo_hedy_interpreter::{Level, Vocabulary, parse};

#[test]
fn deeply_nested_source_returns_diagnostics_without_aborting() {
    const CHILD: &str = "HEDY_DEPTH_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--nocapture",
                "--exact",
                "deeply_nested_source_returns_diagnostics_without_aborting",
            ])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success(), "parsing terminated the host");
        return;
    }
    std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(|| {
            let nested = format!("{}1{}", "(".repeat(20_000), ")".repeat(20_000));
            let sum = vec!["1"; 10_000].join("+");
            let unary = format!("{}1", "-".repeat(10_000));
            let indexes = format!("a{}", "[0]".repeat(3_000));
            for expression in [nested, sum, unary, indexes] {
                let source = format!("print({expression})");
                let diagnostics =
                    parse(&source, Level::Sixteen, &Vocabulary::english()).unwrap_err();
                assert!(diagnostics[0].message.contains("limit"));
            }
            let mut blocks = String::new();
            for depth in 0..100 {
                blocks.push_str(&"  ".repeat(depth));
                blocks.push_str("if true:\n");
            }
            blocks.push_str(&"  ".repeat(100));
            blocks.push_str("print(1)");
            let diagnostics = parse(&blocks, Level::Sixteen, &Vocabulary::english()).unwrap_err();
            assert!(
                diagnostics
                    .iter()
                    .any(|error| error.message.contains("limit"))
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn ordinary_nested_expressions_and_blocks_still_parse() {
    let program = "def f(n):\n  if n > 0:\n    return (n + 1) * 2\n  return 0\nprint(f(3))";
    parse(program, Level::Sixteen, &Vocabulary::english()).unwrap();
}
