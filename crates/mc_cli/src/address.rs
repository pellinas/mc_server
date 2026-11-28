use mc_config::ClientCfg;

use crate::error::{AddressReason, Error, Result};

fn invalid(raw: &str, reason: AddressReason) -> Error {
    Error::ErrorInvalidAddress {
        value: raw.to_string(),
        reason,
    }
}

/// Valida el formato `host:puerto`. El host no se valida como IP para
/// aceptar hostnames; el valor se devuelve sin modificar.
pub fn validate_address(raw: &str) -> Result<String> {
    let (host, port) = raw
        .rsplit_once(':')
        .ok_or_else(|| invalid(raw, AddressReason::MissingSeparator))?;

    if host.trim().is_empty() {
        return Err(invalid(raw, AddressReason::EmptyHost));
    }

    // u16::from_str acepta un '+' inicial, por eso se comprueban los dígitos antes.
    if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(raw, AddressReason::PortNotNumber));
    }

    match port.parse::<u16>() {
        Ok(p) if p != 0 => Ok(raw.to_string()),
        _ => Err(invalid(raw, AddressReason::PortOutOfRange)),
    }
}

/// Resuelve la dirección del daemon: el flag tiene prioridad sobre la config.
/// La dirección de la config no se valida (comportamiento previo).
pub fn resolve_address(flag: Option<&str>, client: &ClientCfg) -> Result<String> {
    match flag {
        Some(raw) => validate_address(raw),
        None => Ok(client.get_addr()),
    }
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, Parser};

    use super::*;
    use crate::cli::Cli;

    fn cfg() -> ClientCfg {
        ClientCfg {
            host: "10.1.2.3".into(),
            port: 7110,
        }
    }

    #[test]
    fn resolve_prefers_flag_over_config() {
        let got = resolve_address(Some("127.0.0.1:9000"), &cfg()).expect("valid address");
        assert_eq!(got, "127.0.0.1:9000");
    }

    #[test]
    fn cli_parses_long_and_short_address_flag() {
        for args in [
            ["mc", "--address", "127.0.0.1:9000", "status"],
            ["mc", "-a", "127.0.0.1:9000", "status"],
        ] {
            let cli = Cli::try_parse_from(args).expect("parse");
            assert_eq!(cli.address.as_deref(), Some("127.0.0.1:9000"));
            let got = resolve_address(cli.address.as_deref(), &cfg()).expect("valid address");
            assert_eq!(got, "127.0.0.1:9000");
        }
    }

    #[test]
    fn resolve_without_flag_uses_config() {
        let c = cfg();
        let got = resolve_address(None, &c).expect("config address");
        assert_eq!(got, c.get_addr());
        assert_eq!(got, "10.1.2.3:7110");
    }

    #[test]
    fn cli_address_is_none_by_default() {
        let cli = Cli::try_parse_from(["mc", "status"]).expect("parse");
        assert!(cli.address.is_none());
    }

    #[test]
    fn invalid_addresses_are_rejected_with_value_in_message() {
        for raw in [
            "localhost",
            "127.0.0.1:abc",
            "127.0.0.1:+80",
            "127.0.0.1:",
            "127.0.0.1:0",
            "127.0.0.1:65536",
            ":7110",
            "",
        ] {
            let err = validate_address(raw).expect_err(raw);
            assert!(matches!(err, Error::ErrorInvalidAddress { .. }), "{raw}");
            assert!(
                err.to_string().contains(&format!("'{raw}'")),
                "message for {raw:?}: {err}"
            );
        }
    }

    #[test]
    fn resolve_rejects_invalid_flag_even_with_valid_config() {
        assert!(resolve_address(Some("foo"), &cfg()).is_err());
    }

    #[test]
    fn help_does_not_show_old_default_and_mentions_config() {
        let help = Cli::command().render_long_help().to_string();
        assert!(!help.contains("0.0.0.0:8080"));
        assert!(help.contains("--address"));
        assert!(help.contains("config"));
        assert!(
            !help
                .lines()
                .any(|l| l.contains("--address") && l.contains("default: ")),
            "{help}"
        );
    }

    #[test]
    fn hostnames_are_accepted() {
        assert_eq!(
            validate_address("localhost:7110").expect("ok"),
            "localhost:7110"
        );
        assert!(validate_address("mc.example.com:25575").is_ok());
    }

    #[test]
    fn bracketed_ipv6_is_accepted() {
        assert!(validate_address("[::1]:7110").is_ok());
    }

    #[test]
    fn port_limits_are_valid() {
        assert!(validate_address("127.0.0.1:1").is_ok());
        assert!(validate_address("127.0.0.1:65535").is_ok());
    }
}
