use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

struct SourceFile(PathBuf);

impl SourceFile {
    fn new(extension: &str, source: &str) -> Self {
        let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "potoo-potoo-hedy-{}-{id}.{extension}",
            std::process::id()
        ));
        fs::write(&path, source).expect("temporary source should be writable");
        Self(path)
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn run_source(source: &str, prefix_args: &[&str], input: Option<&[u8]>) -> Output {
    let source = SourceFile::new("hedy", source);
    let mut child = Command::new(env!("CARGO_BIN_EXE_potoo-hedy"))
        .args(prefix_args)
        .arg(&source.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("CLI should start");
    if let Some(input) = input {
        child
            .stdin
            .as_mut()
            .expect("stdin should be piped")
            .write_all(input)
            .expect("test input should be writable");
    }
    drop(child.stdin.take());
    child.wait_with_output().expect("CLI should finish")
}

fn assert_output(output: &Output, expected: &[u8]) {
    assert!(
        output.status.success(),
        "CLI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, expected);
}

#[test]
fn cli_runs_documented_example_and_matches_exact_stdout() {
    let output = run_source("print(\"Hello\")\n", &["--level", "13"], None);
    assert_output(&output, b"Hello\n");
}

#[test]
fn cli_prints_multiple_expressions_without_partial_output_on_failure() {
    let output = run_source("print(\"value\", 1, 2)\n", &["--level", "13"], None);
    assert_output(&output, b"value 1 2\n");

    let failed = run_source("print(1, missing)\n", &["--level", "13"], None);
    assert_eq!(failed.status.code(), Some(1));
    assert!(failed.stdout.is_empty());
}

#[test]
fn cli_reads_standard_input_and_matches_exact_stdout() {
    let output = run_source(
        "answer is input()\nprint(answer)\n",
        &["--level", "13"],
        Some(b"42\n"),
    );
    assert_output(&output, b"42\n");
}

#[test]
fn cli_flushes_input_prompt_before_waiting_for_stdin() {
    let source = SourceFile::new("hedy", "answer is input(\"Name? \")\nprint(answer)\n");
    let mut child = Command::new(env!("CARGO_BIN_EXE_potoo-hedy"))
        .args(["--level", "13"])
        .arg(&source.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("CLI should start");
    let mut stdin = child.stdin.take().expect("stdin should be piped");
    let mut stdout = child.stdout.take().expect("stdout should be piped");
    let (prompt_sender, prompt_receiver) = mpsc::channel();
    let reader = thread::spawn(move || {
        let mut first_read = [0; 64];
        let count = stdout
            .read(&mut first_read)
            .expect("stdout should be readable");
        prompt_sender
            .send(first_read[..count].to_vec())
            .expect("prompt receiver should remain available");
        let mut remaining = Vec::new();
        stdout
            .read_to_end(&mut remaining)
            .expect("remaining stdout should be readable");
        let mut output = first_read[..count].to_vec();
        output.extend(remaining);
        output
    });

    let prompt = prompt_receiver.recv_timeout(Duration::from_secs(2));
    stdin
        .write_all(b"Ada\n")
        .expect("test input should be writable");
    drop(stdin);
    let status = child.wait().expect("CLI should finish");
    let output = reader.join().expect("stdout reader should finish");

    assert!(status.success(), "CLI should accept the input");
    assert_eq!(
        prompt.expect("input prompt should be flushed first"),
        b"Name? "
    );
    assert_eq!(output, b"Name? Ada\n");
}

#[test]
fn cli_executes_reference_feature_and_matches_exact_stdout() {
    let output = run_source(
        "for i in range(0, 3):\n  print(i)\n",
        &["--level", "14"],
        None,
    );
    assert_output(&output, b"0\n1\n2\n");
}

#[test]
fn cli_rejects_malformed_source_with_useful_diagnostic() {
    let output = run_source("ask \"name\"\n", &["--level", "13"], None);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("1:"),
        "missing source line and column: {stderr}"
    );
    assert!(
        stderr.to_lowercase().contains("level"),
        "missing useful diagnostic: {stderr}"
    );
}

#[test]
fn cli_flushes_large_buffered_output_on_completion() {
    let output = run_source(
        "for i in range(0, 10000):\n  print(i)\n",
        &["--level", "15"],
        None,
    );
    let expected = (0..10_000)
        .map(|value| format!("{value}\n"))
        .collect::<String>();
    assert_output(&output, expected.as_bytes());
}

#[test]
fn cli_flushes_output_before_reporting_runtime_errors() {
    let output = run_source(
        "print(\"before error\")\nresult = 1 / 0\n",
        &["--level", "15"],
        None,
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"before error\n");
}

#[test]
fn handles_quoted_operators_escapes_and_empty_arguments() {
    assert_output(
        &run_source("x is 'a=b'\nprint x", &["--level", "7"], None),
        b"a=b\n",
    );
    assert_output(
        &run_source("print('a\\nb')", &["--level", "16"], None),
        b"a\nb\n",
    );
    assert_output(
        &run_source("print('1' + '2')", &["--level", "16"], None),
        b"12\n",
    );
    assert!(
        !run_source("print('x',, 'y')", &["--level", "16"], None)
            .status
            .success()
    );
    for source in [
        "def f(x)garbage:\n  return x",
        "def f:",
        "def f(x, x):\n  return x",
    ] {
        assert!(
            !run_source(source, &["--level", "16"], None)
                .status
                .success()
        );
    }
    assert_output(
        &run_source("ask Q?\necho", &["--level", "1"], Some(b"Hedy\n")),
        b"Q?Hedy\n",
    );
}
