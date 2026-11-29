//! Salida de `mc start` contra un daemon falso (tarea 0004, CA5-CA7).

mod common;

use common::{run, text};
use mc_types::tcp::protocol::{ResponsePayload, TcpResponse};
use mc_types::tcp::schemas::StartData;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;
use std::time::Duration;

fn fake_daemon(reply: String) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr").to_string();
    let handle = std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else {
            return;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        let _ = BufReader::new(&stream).read_line(&mut line);
        let _ = stream.write_all(format!("{reply}\n").as_bytes());
        let _ = stream.flush();
    });
    (addr, handle)
}

fn start_reply(public_address: Option<&str>, port: u16) -> String {
    serde_json::to_string(&TcpResponse::ok_with(ResponsePayload::Start(StartData {
        version: "1.21.10".into(),
        public_address: public_address.map(String::from),
        minecraft_port: port,
    })))
    .expect("json")
}

#[test]
fn start_shows_daemon_host_and_minecraft_port() {
    let (addr, h) = fake_daemon(start_reply(None, 25565));
    let o = run(&["--address", &addr, "start"]);
    let out = text(&o);
    let host = addr.split_once(':').expect("host:port").0;
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(
        out.contains(&format!("Connect from Minecraft: {host}:25565")),
        "{out}"
    );
    assert!(
        out.contains("Add it in Minecraft: Multiplayer > Add Server."),
        "{out}"
    );
    let _ = h.join();
}

#[test]
fn start_shows_public_address_verbatim() {
    let (addr, h) = fake_daemon(start_reply(Some("mc.example.com"), 25565));
    let o = run(&["--address", &addr, "start"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(
        out.contains("Connect from Minecraft: mc.example.com"),
        "{out}"
    );
    assert!(!out.contains("mc.example.com:"), "{out}");
    assert!(!out.contains(":25565"), "{out}");
    let _ = h.join();
}
