//! Runs the built examples and checks what their comments and startup lines say.
//!
//! `rocket_server.rs` and `tide_server.rs` are not Cargo example targets, so
//! nothing here runs them.
//!
//! `cargo test --all-features` builds the examples; without every framework
//! feature this file is empty.
#![cfg(all(
    feature = "actix-web",
    feature = "hyper",
    feature = "hyper-util",
    feature = "warp"
))]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(30);

/// The target folder, asked from Cargo: the test binary may be built elsewhere.
fn target_dir() -> PathBuf {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let metadata: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    PathBuf::from(metadata["target_directory"].as_str().unwrap())
}

fn example(name: &str) -> PathBuf {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let path = target_dir()
        .join(profile)
        .join("examples")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    assert!(path.is_file(), "example not built: {}", path.display());
    path
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn post(port: u16, path: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
         Content-Type: application/x-www-form-urlencoded\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    reply
}

/// Start a server example, read its startup lines, and send it a Plivo webhook.
fn serves_plivo(name: &str, port: u16, announced: &[&str]) {
    TcpListener::bind(("0.0.0.0", port))
        .unwrap_or_else(|e| panic!("{name}: port {port} is taken: {e}"));
    let mut child = Running(
        Command::new(example(name))
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );

    let (tx, rx) = mpsc::channel();
    let stdout = child.0.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let _ = tx.send(line);
        }
    });
    let mut printed = String::new();
    while !announced.iter().all(|want| printed.contains(want)) {
        let line = rx
            .recv_timeout(WAIT)
            .unwrap_or_else(|_| panic!("{name}: printed {printed:?}, expected {announced:?}"));
        printed.push_str(&line);
        printed.push('\n');
    }

    let start = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(start.elapsed() < WAIT, "{name}: nothing listens on {port}");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(child.0.try_wait().unwrap().is_none(), "{name}: exited");

    let reply = post(
        port,
        "/webhooks/plivo",
        "From=%2B15550001111&To=%2B15550002222&Text=hello-from-the-test",
    );
    assert!(reply.starts_with("HTTP/1.1 200"), "{name}: {reply}");
    assert!(reply.contains("hello-from-the-test"), "{name}: {reply}");
}

// One test, so the examples that share port 3000 run one at a time.
#[test]
fn server_examples_serve_the_plivo_route_they_announce() {
    let posts = "POST http://localhost:3000/webhooks/plivo";
    serves_plivo(
        "actix_server",
        3000,
        &["listening on http://localhost:3000", posts],
    );
    serves_plivo(
        "hyper_server",
        3000,
        &[
            "listening on http://0.0.0.0:3000",
            "POST http://0.0.0.0:3000/webhooks/plivo",
        ],
    );
    serves_plivo(
        "warp_server",
        3000,
        &["listening on http://localhost:3000", posts],
    );
    serves_plivo(
        "unified_webhook",
        3000,
        &["Listening on http://0.0.0.0:3000"],
    );
}

#[test]
fn generic_integration_example_runs() {
    let out = Command::new(example("generic_integration"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn send_plivo_example_names_the_flag_and_variable_it_needs() {
    let out = Command::new(example("send_plivo"))
        .env_remove("PLIVO_AUTH_ID")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("missing --auth-id (arg --auth-id or env PLIVO_AUTH_ID)"),
        "{err}"
    );
}
