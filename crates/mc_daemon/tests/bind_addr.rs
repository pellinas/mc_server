//! CA3: el daemon escucha en `[daemon] bind`, no en `[client]`.

use mc_types::server::state::ServerState;
use mc_types::tcp::protocol::{ResponsePayload, TcpRequest, TcpResponse};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

struct Guard(Child);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Copia mínima de `isolate` de `mc_cli/tests/common`: quita `RUN_MODE` y `APP__*`
/// sin distinguir mayúsculas y sin `env_clear()` (Windows necesita `SystemRoot`).
fn isolate(cmd: &mut Command) {
    let mut keys: Vec<OsString> = std::env::vars_os().map(|(k, _)| k).collect();
    keys.extend(cmd.get_envs().map(|(k, _)| k.to_os_string()));
    for k in keys {
        let up = k.to_string_lossy().to_uppercase();
        if up == "RUN_MODE" || up.starts_with("APP__") {
            cmd.env_remove(&k);
        }
    }
}

#[test]
fn daemon_listens_on_daemon_bind_not_client() {
    // Puerto B ocupado: es el de `[client]`; si el daemon intentara usarlo, moriría.
    let busy = TcpListener::bind("127.0.0.1:0").expect("bind busy");
    let port_b = busy.local_addr().expect("addr").port();
    let port_a = {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind free");
        l.local_addr().expect("addr").port()
    };

    let dir = std::env::temp_dir().join(format!("mc_daemon_bind_{}_{port_a}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tempdir");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mc_daemon"));
    isolate(&mut cmd);
    cmd.current_dir(&dir)
        .env("APP__DAEMON__BIND", format!("127.0.0.1:{port_a}"))
        .env("APP__CLIENT__HOST", "127.0.0.1")
        .env("APP__CLIENT__PORT", port_b.to_string())
        .env("NO_COLOR", "1")
        .env("RUST_LOG", "info")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    cmd.env("XDG_CONFIG_HOME", &dir).env("HOME", &dir);

    let mut child = cmd.spawn().expect("spawn mc_daemon");
    let stdout = child.stdout.take().expect("stdout");
    let stderr = child.stderr.take().expect("stderr");
    let _guard = Guard(child);

    // Se leen ambos flujos: tracing escribe en stdout, los errores van a stderr.
    let (tx, rx) = mpsc::channel::<String>();
    let tx2 = tx.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let err_handle = std::thread::spawn(move || {
        let mut s = String::new();
        let mut r = stderr;
        let _ = r.read_to_string(&mut s);
        let _ = tx2.send(format!("[stderr] {s}"));
    });

    let deadline = Instant::now() + Duration::from_secs(20);
    let listening = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(line) if line.contains("daemon TCP listening on") => break line,
            Ok(line) if line.starts_with("[stderr]") => {
                panic!("el daemon terminó antes de escuchar: {line}")
            }
            Ok(_) => {}
            Err(e) => panic!("sin línea de escucha del daemon: {e}"),
        }
    };
    assert!(
        listening.contains(&format!("127.0.0.1:{port_a}")),
        "{listening}"
    );

    let mut stream = TcpStream::connect(("127.0.0.1", port_a)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    let req = serde_json::to_string(&TcpRequest::Status).expect("ser");
    stream
        .write_all(format!("{req}\n").as_bytes())
        .expect("write");
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).expect("read");
    let resp: TcpResponse = serde_json::from_str(line.trim()).expect("parse");
    assert!(resp.success);
    assert!(matches!(
        resp.data,
        ResponsePayload::Status(ServerState::Stopped)
    ));

    drop(_guard);
    let _ = err_handle.join();
    drop(busy);
    let _ = std::fs::remove_dir_all(&dir);
}
