//! Tests de integración del flag `--address` contra el binario real, sin daemon.

use std::ffi::OsString;
use std::process::{Command, Output};

use mc_cli::address::{resolve_address, validate_address};
use mc_config::ClientCfg;

const CONNECT_LOG: &str = "Attempting to establish TCP connection";

/// Quita del entorno del hijo `RUN_MODE` y `APP__*`, tanto los heredados como
/// los puestos ya en `cmd`. Sin distinguir mayusculas (Windows no las distingue
/// y `config::Environment` compara el prefijo en minusculas). No usa
/// `env_clear()`: en Windows el hijo necesita `SystemRoot` para Winsock.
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

/// Construye el comando con cwd en `dir`, aplica `pre` (simula entorno
/// heredado), aisla `RUN_MODE`/`APP__*` y, en Unix, la config del SO.
fn isolated_cmd(args: &[&str], dir: &std::path::Path, pre: &[(&str, &str)]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mc_cli"));
    cmd.args(args).current_dir(dir);
    for (k, v) in pre {
        cmd.env(k, v);
    }
    isolate(&mut cmd);
    #[cfg(unix)]
    cmd.env("XDG_CONFIG_HOME", dir).env("HOME", dir);
    cmd
}

/// Lanza el binario aislado. `extra` se aplica despues de `isolate`.
fn run_with_env(args: &[&str], extra: &[(&str, &str)]) -> Output {
    // El TempDir debe seguir vivo hasta que termine `output()`.
    let dir = tempfile::tempdir().expect("tempdir");
    let mut cmd = isolated_cmd(args, dir.path(), &[]);
    for (k, v) in extra {
        cmd.env(k, v);
    }
    cmd.output().expect("spawn mc_cli")
}

fn run(args: &[&str]) -> Output {
    run_with_env(args, &[])
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// Lanza con `-v` una direccion invalida y comprueba fallo, valor en la salida
/// y ausencia del intento de conexion.
fn assert_rejected_without_connecting(addr: &str) {
    let out = run(&["-v", "--address", addr, "status"]);
    let t = text(&out);
    assert!(!out.status.success(), "{addr}: {t}");
    assert!(t.contains(addr), "{addr}: {t}");
    assert!(!t.contains(CONNECT_LOG), "{addr} no debe conectar: {t}");
    assert!(!t.contains("Getting status"), "{addr}: {t}");
}

#[test]
fn invalid_address_fails_with_value_and_does_not_connect() {
    assert_rejected_without_connecting("foo");
}

#[test]
fn invalid_port_via_short_flag_fails_with_value() {
    let out = run(&["-v", "-a", "127.0.0.1:99999", "status"]);
    let t = text(&out);
    assert!(!out.status.success(), "{t}");
    assert!(t.contains("127.0.0.1:99999"), "{t}");
    assert!(!t.contains(CONNECT_LOG), "{t}");
    assert!(!t.contains("Getting status"), "{t}");
}

#[test]
fn new_invalid_forms_fail_without_connecting() {
    for addr in [
        "0.0.0.0:7110",
        "::1:7110",
        "tcp://localhost:7110",
        "127.0.0.1:",
        "[::ffff:0.0.0.0]:7110",
    ] {
        assert_rejected_without_connecting(addr);
    }
}

#[test]
fn inherited_app_vars_are_ignored() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = isolated_cmd(
        &["-v", "--address", "foo", "status"],
        dir.path(),
        &[("APP__CLIENT__PORT", "abc"), ("RUN_MODE", "nope")],
    )
    .output()
    .expect("spawn mc_cli");
    let t = text(&out);
    assert!(!out.status.success(), "{t}");
    assert!(t.contains("foo"), "se debio llegar a validar: {t}");
    assert!(!t.contains(CONNECT_LOG), "{t}");
}

#[test]
fn isolate_removes_run_mode_and_app_vars_case_insensitively() {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mc_cli"));
    cmd.env("RUN_MODE", "x")
        .env("APP__A__B", "1")
        .env("app__lower", "1")
        .env("KEEP_ME", "1");
    isolate(&mut cmd);
    let envs: std::collections::HashMap<_, _> = cmd
        .get_envs()
        .map(|(k, v)| (k.to_string_lossy().to_uppercase(), v.is_some()))
        .collect();
    assert_eq!(envs.get("RUN_MODE"), Some(&false));
    assert_eq!(envs.get("APP__A__B"), Some(&false));
    assert_eq!(envs.get("APP__LOWER"), Some(&false));
    assert_eq!(envs.get("KEEP_ME"), Some(&true));
}

#[test]
fn valid_address_to_closed_port_attempts_connection() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    let addr = format!("127.0.0.1:{port}");
    let out = run(&["-v", "--address", &addr, "status"]);
    let t = text(&out);
    assert!(!out.status.success(), "{t}");
    assert!(t.contains(CONNECT_LOG), "control positivo: {t}");
}

#[test]
fn run_with_env_applies_extra_after_isolation() {
    // Con APP__CLIENT__PORT=abc puesto a proposito, la config falla antes de
    // validar o conectar: no aparece el intento de conexion.
    let out = run_with_env(&["-v", "status"], &[("APP__CLIENT__PORT", "abc")]);
    let t = text(&out);
    assert!(!out.status.success(), "{t}");
    assert!(!t.contains(CONNECT_LOG), "{t}");
    assert!(
        t.contains("client.port") || t.contains("abc"),
        "el error debe venir de la config contaminada: {t}"
    );
}

#[test]
fn help_has_no_old_default_and_mentions_config() {
    let out = run(&["--help"]);
    let t = text(&out);
    assert!(out.status.success(), "{t}");
    assert!(!t.contains("0.0.0.0:8080"), "{t}");
    assert!(!t.contains("[default:"), "{t}");
    assert!(t.contains("--address"), "{t}");
    assert!(t.to_lowercase().contains("config"), "{t}");
}

#[test]
fn extra_invalid_forms_are_rejected() {
    for raw in [
        "   :7110",
        "host:-1",
        "host:7110:",
        "host:1 ",
        "host: 80",
        "host:١٢٣",
    ] {
        assert!(
            validate_address(raw).is_err(),
            "{raw:?} debería ser inválido"
        );
    }
}

#[test]
fn valid_forms_are_returned_unchanged() {
    for raw in [
        "localhost:7110",
        "mc.example.com:25575",
        "mc_daemon:7110",
        "a-b.c:1",
        "127.0.0.1:1",
        "127.0.0.1:65535",
        "[::1]:7110",
    ] {
        assert_eq!(validate_address(raw).expect(raw), raw);
    }
}

#[test]
fn bind_address_is_no_longer_valid() {
    assert!(validate_address("0.0.0.0:65535").is_err());
}

#[test]
fn invalid_flag_is_not_masked_by_config() {
    let cfg = ClientCfg {
        host: "10.1.2.3".into(),
        port: 7110,
    };
    assert!(resolve_address(Some("localhost"), &cfg).is_err());
    assert_eq!(resolve_address(None, &cfg).expect("cfg"), "10.1.2.3:7110");
}
