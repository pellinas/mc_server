use std::net::{Ipv4Addr, Ipv6Addr};

use mc_config::ClientCfg;

use crate::error::{AddressReason, Error, Result};

fn invalid(raw: &str, reason: AddressReason) -> Error {
    Error::ErrorInvalidAddress {
        value: raw.to_string(),
        reason,
    }
}

enum HostPart<'a> {
    Bracketed(&'a str),
    Plain(&'a str),
}

/// Valida `host:puerto` o `[ipv6]:puerto`. Reglas, en este orden (la primera
/// que falla decide el motivo): esquema `://`; estructura (corchetes,
/// separador, puerto presente); host (espacios, IPv6 entre corchetes, IPv4
/// estricta, sintaxis de hostname, direcciones de escucha); puerto decimal
/// 1-65535. No resuelve DNS; el valor se devuelve sin modificar.
pub fn validate_address(raw: &str) -> Result<String> {
    if raw.contains("://") {
        return Err(invalid(raw, AddressReason::Scheme));
    }

    let (host, port) = split_host_port(raw)?;
    match host {
        HostPart::Bracketed(inner) => check_bracketed(raw, inner)?,
        HostPart::Plain(host) => check_plain_host(raw, host)?,
    }
    check_port(raw, port)?;
    Ok(raw.to_string())
}

fn split_host_port(raw: &str) -> Result<(HostPart<'_>, &str)> {
    if let Some(after) = raw.strip_prefix('[') {
        let (inner, rest) = after
            .split_once(']')
            .ok_or_else(|| invalid(raw, AddressReason::UnclosedBracket))?;
        let port = rest
            .strip_prefix(':')
            .ok_or_else(|| invalid(raw, AddressReason::MissingPort))?;
        Ok((HostPart::Bracketed(inner), port))
    } else {
        let (host, port) = raw
            .rsplit_once(':')
            .ok_or_else(|| invalid(raw, AddressReason::MissingSeparator))?;
        Ok((HostPart::Plain(host), port))
    }
}

fn check_bracketed(raw: &str, inner: &str) -> Result<()> {
    if inner.chars().any(char::is_whitespace) {
        return Err(invalid(raw, AddressReason::HostWhitespace));
    }
    let ip = inner
        .parse::<Ipv6Addr>()
        .map_err(|_| invalid(raw, AddressReason::BracketNotIpv6))?;
    if ip.is_unspecified() {
        return Err(invalid(raw, AddressReason::BindAddress));
    }
    Ok(())
}

fn check_plain_host(raw: &str, host: &str) -> Result<()> {
    if host.is_empty() {
        return Err(invalid(raw, AddressReason::EmptyHost));
    }
    if host.chars().any(char::is_whitespace) {
        return Err(invalid(raw, AddressReason::HostWhitespace));
    }
    if host.contains(':') {
        return Err(invalid(raw, AddressReason::UnbracketedIpv6));
    }

    // Última etiqueta numérica: el host entero tiene que ser una IPv4 completa.
    let last = host.rsplit('.').next().unwrap_or_default();
    if !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()) {
        let ip = host
            .parse::<Ipv4Addr>()
            .map_err(|_| invalid(raw, AddressReason::InvalidIpv4))?;
        if ip.is_unspecified() {
            return Err(invalid(raw, AddressReason::BindAddress));
        }
        return Ok(());
    }

    if !is_valid_hostname(host) {
        return Err(invalid(raw, AddressReason::InvalidHostname));
    }
    Ok(())
}

fn is_valid_hostname(host: &str) -> bool {
    host.len() <= 253
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && host
            .split('.')
            .all(|l| (1..=63).contains(&l.len()) && !l.starts_with('-') && !l.ends_with('-'))
}

fn check_port(raw: &str, port: &str) -> Result<()> {
    if port.is_empty() {
        return Err(invalid(raw, AddressReason::MissingPort));
    }
    // u16::from_str acepta un '+' inicial, por eso se comprueban los dígitos antes.
    if !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(raw, AddressReason::PortNotNumber));
    }
    match port.parse::<u16>() {
        Ok(p) if p != 0 => Ok(()),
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
