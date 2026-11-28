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
    // `to_ipv4_mapped` (no `to_ipv4`): solo `::ffff:a.b.c.d`, sin formas obsoletas.
    if ip.is_unspecified() || ip.to_ipv4_mapped().is_some_and(|v4| v4.is_unspecified()) {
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

    use crate::error::AddressReason as R;

    fn reason_of(raw: &str) -> AddressReason {
        match validate_address(raw) {
            Err(Error::ErrorInvalidAddress { reason, .. }) => reason,
            other => panic!("{raw:?}: {other:?}"),
        }
    }

    fn assert_reason(cases: &[&str], want: AddressReason) {
        for raw in cases {
            assert_eq!(reason_of(raw), want, "{raw}");
        }
    }

    #[test]
    fn scheme_is_rejected_first() {
        assert_reason(
            &[
                "tcp://localhost:7110",
                "http://127.0.0.1:7110",
                "tcp://[::1]:7110",
            ],
            R::Scheme,
        );
    }

    #[test]
    fn unbracketed_ipv6_is_rejected() {
        assert_reason(&["::1:7110", "a:b:80"], R::UnbracketedIpv6);
    }

    #[test]
    fn bracket_forms() {
        assert_eq!(validate_address("[::1]:7110").expect("ok"), "[::1]:7110");
        assert_reason(&["[::1:7110"], R::UnclosedBracket);
        assert_reason(&["[]:7110", "[localhost]:7110"], R::BracketNotIpv6);
        assert_reason(&["[::1]", "[::1]7110", "[::1]:"], R::MissingPort);
        assert_ne!(reason_of("[::1]"), R::PortNotNumber);
    }

    #[test]
    fn empty_port_is_missing_port() {
        assert_reason(&["127.0.0.1:", "localhost:"], R::MissingPort);
        assert_reason(&["127.0.0.1:abc"], R::PortNotNumber);
    }

    #[test]
    fn hostname_syntax() {
        let label63 = "a".repeat(63);
        let host253 = [&label63, &label63, &label63, &"a".repeat(61)]
            .map(String::as_str)
            .join(".");
        assert_eq!(host253.len(), 253);
        let host254 = [&label63, &label63, &label63, &"a".repeat(62)]
            .map(String::as_str)
            .join(".");
        assert_eq!(host254.len(), 254);

        for ok in [
            "localhost:7110".to_string(),
            "mc_daemon:7110".to_string(),
            "mc-server.local:7110".to_string(),
            "mc.example.com:7110".to_string(),
            format!("{host253}:80"),
            format!("{label63}:80"),
        ] {
            assert_eq!(validate_address(&ok).expect(&ok), ok);
        }

        for bad in [
            "foo/bar:80".to_string(),
            "a@b:80".to_string(),
            "münchen.de:80".to_string(),
            "-a.com:80".to_string(),
            "a-.com:80".to_string(),
            "a..b:80".to_string(),
            ".a:80".to_string(),
            "a.:80".to_string(),
            format!("{}:80", "a".repeat(64)),
            format!("{host254}:80"),
        ] {
            assert_eq!(reason_of(&bad), R::InvalidHostname, "{bad}");
        }
    }

    #[test]
    fn whitespace_in_host() {
        assert_reason(
            &[
                " localhost:7110",
                "local host:7110",
                "localhost\t:7110",
                "[ ::1]:7110",
            ],
            R::HostWhitespace,
        );
    }

    #[test]
    fn strict_ipv4() {
        assert_reason(
            &[
                "127.1:80",
                "1.2.3:80",
                "999.1.1.1:80",
                "0x7f.0.0.1:80",
                "010.0.0.1:80",
            ],
            R::InvalidIpv4,
        );
        assert!(validate_address("127.0.0.1:80").is_ok());
    }

    #[test]
    fn bind_addresses_rejected() {
        assert_reason(
            &[
                "0.0.0.0:7110",
                "[::]:7110",
                "[0:0:0:0:0:0:0:0]:7110",
                "[::ffff:0.0.0.0]:7110",
                "[::ffff:0:0]:7110",
                "[0:0:0:0:0:ffff:0:0]:7110",
                "[::FFFF:0.0.0.0]:7110",
            ],
            R::BindAddress,
        );
        for raw in ["[::ffff:127.0.0.1]:7110", "[::ffff:0.0.0.1]:7110"] {
            assert_eq!(validate_address(raw).expect(raw), raw);
        }
        assert!(R::BindAddress.to_string().contains("127.0.0.1"));
    }

    #[test]
    fn valid_forms_returned_unchanged() {
        for raw in [
            "localhost:7110",
            "mc.example.com:25575",
            "mc_daemon:7110",
            "127.0.0.1:1",
            "127.0.0.1:65535",
            "[::1]:7110",
        ] {
            assert_eq!(validate_address(raw).expect(raw), raw);
        }
    }

    const ALL: [AddressReason; 13] = [
        R::MissingSeparator,
        R::EmptyHost,
        R::PortNotNumber,
        R::PortOutOfRange,
        R::MissingPort,
        R::Scheme,
        R::UnbracketedIpv6,
        R::UnclosedBracket,
        R::BracketNotIpv6,
        R::InvalidHostname,
        R::HostWhitespace,
        R::InvalidIpv4,
        R::BindAddress,
    ];

    // Match exhaustivo: una variante nueva sin ejemplo deja de compilar.
    fn sample(r: AddressReason) -> &'static str {
        match r {
            R::MissingSeparator => "localhost",
            R::EmptyHost => ":7110",
            R::PortNotNumber => "127.0.0.1:abc",
            R::PortOutOfRange => "127.0.0.1:0",
            R::MissingPort => "127.0.0.1:",
            R::Scheme => "tcp://localhost:7110",
            R::UnbracketedIpv6 => "::1:7110",
            R::UnclosedBracket => "[::1:7110",
            R::BracketNotIpv6 => "[localhost]:7110",
            R::InvalidHostname => "foo/bar:80",
            R::HostWhitespace => "local host:7110",
            R::InvalidIpv4 => "127.1:80",
            R::BindAddress => "0.0.0.0:7110",
        }
    }

    /// Match exhaustivo: al añadir una variante el compilador obliga a darle
    /// un índice aquí; hay que subir también `COUNT` y añadirla a `ALL`.
    fn idx(r: AddressReason) -> usize {
        match r {
            R::MissingSeparator => 0,
            R::EmptyHost => 1,
            R::PortNotNumber => 2,
            R::PortOutOfRange => 3,
            R::MissingPort => 4,
            R::Scheme => 5,
            R::UnbracketedIpv6 => 6,
            R::UnclosedBracket => 7,
            R::BracketNotIpv6 => 8,
            R::InvalidHostname => 9,
            R::HostWhitespace => 10,
            R::InvalidIpv4 => 11,
            R::BindAddress => 12,
        }
    }
    const COUNT: usize = 13;

    #[test]
    fn all_lists_every_variant_in_order() {
        assert_eq!(ALL.len(), COUNT);
        for (i, r) in ALL.into_iter().enumerate() {
            assert_eq!(idx(r), i, "{r:?} fuera de sitio en ALL");
        }
    }

    #[test]
    fn every_rule_has_its_variant() {
        for r in ALL {
            assert_eq!(reason_of(sample(r)), r, "{}", sample(r));
        }
    }

    #[test]
    fn reason_texts_are_distinct() {
        let texts: std::collections::HashSet<String> = ALL.iter().map(|r| r.to_string()).collect();
        assert_eq!(texts.len(), ALL.len());
    }
}
