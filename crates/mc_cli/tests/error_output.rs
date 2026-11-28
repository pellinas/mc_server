//! Tests de integracion de la salida de errores del CLI (tarea 0003).

mod common;

use common::{run, run_with_env, text};
use mc_types::server::state::ServerState;
use mc_types::tcp::protocol::{ResponsePayload, TcpResponse};
use mc_types::tcp::schemas::Op;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Output;
use std::thread::JoinHandle;
use std::time::Duration;

const ADDR_HINT: &str = "  hint: pass --address as host:port, e.g. 127.0.0.1:7110, or omit it to use the [client] config";

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("")
}

fn assert_no_ansi(o: &Output) {
    assert!(!text(o).contains("\x1b["), "ANSI en la salida: {}", text(o));
}

/// Daemon falso: acepta una conexion, lee la linea de peticion, responde
/// (si `reply` es `Some`) y suelta el stream.
fn fake_daemon(reply: Option<String>) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr").to_string();
    let handle = std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let _ = BufReader::new(&stream).read_line(&mut line);
        if let Some(r) = reply {
            let _ = stream.write_all(format!("{r}\n").as_bytes());
            let _ = stream.flush();
        }
    });
    (addr, handle)
}

/// Direccion de un puerto cerrado en loopback.
fn closed_addr() -> String {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let a = l.local_addr().expect("addr").to_string();
    drop(l);
    a
}

fn caused_by_lines(s: &str) -> Vec<&str> {
    s.lines()
        .filter_map(|l| l.strip_prefix("  caused by: "))
        .collect()
}

fn assert_causes_not_repeated(o: &Output) {
    let all = text(o);
    for c in caused_by_lines(&stderr(o)) {
        assert_eq!(
            all.matches(c).count(),
            1,
            "la causa {c:?} se repite en:\n{all}"
        );
    }
}

#[test]
fn invalid_address_reports_usage_error() {
    let o = run(&["--address", "foo", "status"]);
    let err = stderr(&o);
    let first = first_line(&err);
    assert!(first.starts_with("error: "), "{err}");
    assert!(first.contains("'foo'"), "{err}");
    assert!(err.lines().any(|l| l == ADDR_HINT), "{err}");
    let all = text(&o);
    for bad in ["ErrorInvalidAddress", "{", "}"] {
        assert!(!all.contains(bad), "contiene {bad:?}: {all}");
    }
    assert_eq!(o.status.code(), Some(2));
    assert_no_ansi(&o);
}

#[test]
fn connection_failure_reports_address_cause_and_hint() {
    let addr = closed_addr();
    let o = run(&["--address", &addr, "status"]);
    let err = stderr(&o);
    assert_eq!(
        first_line(&err),
        format!("error: could not connect to daemon at {addr}"),
        "{err}"
    );
    assert!(!caused_by_lines(&err).is_empty(), "{err}");
    let hint = err
        .lines()
        .find_map(|l| l.strip_prefix("  hint: "))
        .unwrap_or_else(|| panic!("sin hint: {err}"));
    assert!(hint.contains(&addr), "{err}");
    assert!(hint.contains("cargo run -p mc_daemon"), "{err}");
    assert_eq!(o.status.code(), Some(1));
    assert_causes_not_repeated(&o);
    assert_no_ansi(&o);
}

#[test]
fn config_failure_reports_cause_and_hint() {
    let o = run_with_env(&["status"], &[("APP__CLIENT__PORT", "abc")]);
    let err = stderr(&o);
    assert_eq!(first_line(&err), "error: failed to load config", "{err}");
    let causes = caused_by_lines(&err);
    assert!(
        causes
            .iter()
            .any(|c| c.contains("client.port") || c.contains("abc")),
        "{err}"
    );
    let hint = err
        .lines()
        .find_map(|l| l.strip_prefix("  hint: "))
        .unwrap_or_else(|| panic!("sin hint: {err}"));
    assert!(hint.starts_with("check RUN_MODE (default: dev)"), "{err}");
    assert_eq!(o.status.code(), Some(1));
    assert_causes_not_repeated(&o);
    assert_no_ansi(&o);
}

#[test]
fn no_subcommand_shows_help_and_exits_2() {
    let o = run(&[]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("Usage:"), "{err}");
    assert!(err.contains("Commands:"), "{err}");

    // Con flags pero sin subcomando: ayuda antes de cargar la config.
    let o = run_with_env(&["-v"], &[("APP__CLIENT__PORT", "abc")]);
    let err = stderr(&o);
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.contains("Usage:"), "{err}");
    assert!(!text(&o).contains("failed to load config"), "{err}");
}

#[test]
fn help_and_version_exit_0_on_stdout() {
    for flag in ["--help", "--version"] {
        let o = run(&[flag]);
        assert_eq!(o.status.code(), Some(0), "{flag}");
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(!out.trim().is_empty(), "{flag}: stdout vacio");
        for l in text(&o).lines() {
            assert!(!l.starts_with("error:"), "{flag}: {l}");
        }
        if flag == "--version" {
            assert!(out.contains("0.1"), "{out}");
        }
    }
}

#[test]
fn daemon_closing_without_response_is_an_error() {
    let (addr, h) = fake_daemon(None);
    let o = run(&["--address", &addr, "status"]);
    let err = stderr(&o);
    let first = first_line(&err);
    assert!(first.starts_with("error: "), "{err}");
    assert!(first.contains("closed the connection"), "{err}");
    assert!(!text(&o).contains("panicked"), "{err}");
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert_no_ansi(&o);
    let _ = h.join();
}

#[test]
fn client_source_has_no_panics() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/client.rs"))
        .expect("leer client.rs");
    for bad in ["panic!", "unwrap(", "expect("] {
        assert!(!src.contains(bad), "client.rs contiene {bad}");
    }
}

#[test]
fn invalid_json_response_has_no_hint() {
    let (addr, h) = fake_daemon(Some("not json".into()));
    let o = run(&["--address", &addr, "status"]);
    let err = stderr(&o);
    assert!(err.starts_with("error: invalid JSON"), "{err}");
    assert!(!caused_by_lines(&err).is_empty(), "{err}");
    assert!(!err.lines().any(|l| l.contains("hint:")), "{err}");
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert_causes_not_repeated(&o);
    assert_no_ansi(&o);
    let _ = h.join();
}

#[test]
fn daemon_failure_response_is_reported_and_exits_1() {
    let reply =
        serde_json::to_string(&TcpResponse::error("server already running xyz")).expect("json");
    let (addr, h) = fake_daemon(Some(reply));
    let o = run(&["--address", &addr, "status"]);
    let err = stderr(&o);
    assert_eq!(
        first_line(&err),
        "error: server already running xyz",
        "{err}"
    );
    assert!(!err.contains("hint:"), "{err}");
    assert!(!err.contains("caused by:"), "{err}");
    assert!(!text(&o).contains("panicked"), "{err}");
    assert_eq!(text(&o).matches("server already running xyz").count(), 1);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert_no_ansi(&o);
    let _ = h.join();
}

fn unexpected(cmd: &str, payload: ResponsePayload, expected: &str) {
    let reply = serde_json::to_string(&TcpResponse::ok_with(payload)).expect("json");
    let (addr, h) = fake_daemon(Some(reply));
    let o = run(&["--address", &addr, cmd]);
    let err = stderr(&o);
    assert_eq!(first_line(&err), expected, "{err}");
    assert!(!err.contains("hint:"), "{err}");
    assert!(!err.contains("caused by:"), "{err}");
    assert!(!text(&o).contains("panicked"), "{err}");
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert_no_ansi(&o);
    let _ = h.join();
}

#[test]
fn unexpected_payload_is_reported_and_exits_1() {
    unexpected(
        "status",
        ResponsePayload::OpResult(Op {
            player: "Steve".into(),
            op: true,
        }),
        "error: unexpected response from daemon to 'status': got op payload",
    );
}

#[test]
fn unexpected_status_payload_for_stop_is_reported() {
    unexpected(
        "stop",
        ResponsePayload::Status(ServerState::Running),
        "error: unexpected response from daemon to 'stop': got status payload",
    );
}
