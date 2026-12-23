use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::{Value, json};

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn workspace() -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "code-outline-pi-process-{}-{id}",
        std::process::id()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn write_request(input: &mut impl Write, request: Value) {
    writeln!(input, "{request}").unwrap();
    input.flush().unwrap();
}

struct ChildGuard(std::process::Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn jsonl_process_handshakes_and_exits_cleanly_on_shutdown() {
    let root = workspace();
    let mut child = Command::new(env!("CARGO_BIN_EXE_code-outline-pi-helper"))
        .arg("--root")
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();

    write_request(&mut stdin, json!({"protocol": 1, "id": 1, "op": "hello"}));
    stdout.read_line(&mut line).unwrap();
    let hello: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(hello["ok"], true);
    assert_eq!(hello["result"]["protocol"], 1);

    line.clear();
    write_request(
        &mut stdin,
        json!({"protocol": 1, "id": 2, "op": "shutdown"}),
    );
    stdout.read_line(&mut line).unwrap();
    let shutdown: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(shutdown["result"]["shutdown"], true);
    drop(stdin);
    assert!(child.wait().unwrap().success());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn jsonl_process_bounds_oversized_input_and_terminates() {
    let root = workspace();
    let mut child = Command::new(env!("CARGO_BIN_EXE_code-outline-pi-helper"))
        .arg("--root")
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let _ = stdin.write_all(&vec![b'x'; 600_000]);
    let _ = stdin.flush();
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    let failure: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(failure["error"]["code"], "request_too_large");
    drop(stdin);
    assert!(child.wait().unwrap().success());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn jsonl_instances_run_concurrently_and_shutdown_independently() {
    let root = workspace();
    let spawn = || {
        Command::new(env!("CARGO_BIN_EXE_code-outline-pi-helper"))
            .arg("--root")
            .arg(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut first = ChildGuard(spawn());
    let mut second = ChildGuard(spawn());
    let mut first_stdin = first.0.stdin.take().unwrap();
    let mut first_stdout = BufReader::new(first.0.stdout.take().unwrap());
    let mut second_stdin = second.0.stdin.take().unwrap();
    let mut second_stdout = BufReader::new(second.0.stdout.take().unwrap());
    let mut line = String::new();

    write_request(
        &mut first_stdin,
        json!({"protocol": 1, "id": 1, "op": "hello"}),
    );
    write_request(
        &mut second_stdin,
        json!({"protocol": 1, "id": 2, "op": "hello"}),
    );
    first_stdout.read_line(&mut line).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ok"], true);
    line.clear();
    second_stdout.read_line(&mut line).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ok"], true);

    write_request(
        &mut first_stdin,
        json!({"protocol": 1, "id": 3, "op": "shutdown"}),
    );
    line.clear();
    first_stdout.read_line(&mut line).unwrap();
    let first_shutdown: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(first_shutdown["result"]["shutdown"], true);
    drop(first_stdin);
    assert!(first.0.wait().unwrap().success());

    write_request(
        &mut second_stdin,
        json!({"protocol": 1, "id": 3, "op": "hello"}),
    );
    line.clear();
    second_stdout.read_line(&mut line).unwrap();
    let still_live: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(still_live["id"], 3);
    assert_eq!(still_live["ok"], true);
    write_request(
        &mut second_stdin,
        json!({"protocol": 1, "id": 4, "op": "shutdown"}),
    );
    line.clear();
    second_stdout.read_line(&mut line).unwrap();
    let shutdown: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(shutdown["result"]["shutdown"], true);
    drop(second_stdin);
    assert!(second.0.wait().unwrap().success());
    fs::remove_dir_all(root).unwrap();
}
