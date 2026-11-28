//! Tests de integración del flag `--address` contra el binario real, sin daemon.

use std::path::PathBuf;
use std::process::{Command, Output};

use mc_cli::address::{resolve_address, validate_address};
use mc_config::ClientCfg;

fn run(args: &[&str]) -> Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new(env!("CARGO_BIN_EXE_mc_cli"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("spawn mc_cli")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn invalid_address_fails_with_value_and_does_not_connect() {
    let out = run(&["--address", "foo", "status"]);
    let t = text(&out);
    assert!(!out.status.success(), "{t}");
    assert!(t.contains("foo"), "{t}");
    assert!(
        !t.contains("Getting status"),
        "no debe empezar a conectar: {t}"
    );
}

#[test]
fn invalid_port_via_short_flag_fails_with_value() {
    let out = run(&["-a", "127.0.0.1:99999", "status"]);
    let t = text(&out);
    assert!(!out.status.success(), "{t}");
    assert!(t.contains("127.0.0.1:99999"), "{t}");
    assert!(!t.contains("Getting status"), "{t}");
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
    for raw in ["localhost:7110", "a-b.c:1", "0.0.0.0:65535", "[::1]:7110"] {
        assert_eq!(validate_address(raw).expect(raw), raw);
    }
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
