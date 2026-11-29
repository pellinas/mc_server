use thiserror::Error as ThisError;

/// Codigo de salida para errores de uso (el mismo que usa clap).
pub const EXIT_USAGE: u8 = 2;
/// Codigo de salida para el resto de errores.
pub const EXIT_FAILURE: u8 = 1;

#[derive(ThisError, Debug)]
pub enum Error {
    #[error("invalid progress bar template")]
    ErrorPBTemplate(#[from] indicatif::style::TemplateError),
    #[error("failed to load config")]
    ErrorLoadingConfigFile(#[from] mc_config::error::Error),
    #[error("could not connect to daemon at {address}")]
    ErrorIoConnectingToDaemon {
        address: String,
        #[source]
        source: std::io::Error,
    },
    #[error("timed out connecting to daemon")]
    ErrorConnectingTimeout,
    #[error("invalid JSON in daemon request or response")]
    ErrorDeserializingJson(#[from] serde_json::Error),
    #[error("failed to send request to daemon at {address}")]
    ErrorSendingMessage {
        address: String,
        #[source]
        source: tokio_util::codec::LinesCodecError,
    },
    #[error("failed to read response from daemon at {address}")]
    ErrorReadingResponse {
        address: String,
        #[source]
        source: tokio_util::codec::LinesCodecError,
    },
    #[error("daemon at {address} closed the connection without responding")]
    ErrorConnectionClosed { address: String },
    #[error("failed to initialize logger")]
    ErrorBuildingLogger(#[from] tracing::subscriber::SetGlobalDefaultError),
    #[error("{message}")]
    ErrorDaemonResponse { message: String },
    #[error("unexpected response from daemon to '{command}': got {got} payload")]
    ErrorUnexpectedResponse {
        command: &'static str,
        got: &'static str,
    },
    #[error("invalid daemon address '{value}': {reason}")]
    ErrorInvalidAddress {
        value: String,
        reason: AddressReason,
    },
}

impl Error {
    /// Codigo de salida del proceso para este error. `match` exhaustivo a proposito.
    pub fn exit_code(&self) -> u8 {
        match self {
            Error::ErrorInvalidAddress { .. } => EXIT_USAGE,
            Error::ErrorPBTemplate(_)
            | Error::ErrorLoadingConfigFile(_)
            | Error::ErrorIoConnectingToDaemon { .. }
            | Error::ErrorConnectingTimeout
            | Error::ErrorDeserializingJson(_)
            | Error::ErrorSendingMessage { .. }
            | Error::ErrorReadingResponse { .. }
            | Error::ErrorConnectionClosed { .. }
            | Error::ErrorDaemonResponse { .. }
            | Error::ErrorUnexpectedResponse { .. }
            | Error::ErrorBuildingLogger(_) => EXIT_FAILURE,
        }
    }

    /// Pista de solucion, solo cuando hay una clara. `match` exhaustivo a proposito.
    pub fn hint(&self) -> Option<String> {
        match self {
            Error::ErrorInvalidAddress { .. } => Some(
                "pass --address as host:port, e.g. 127.0.0.1:7110, or omit it to use the [client] config"
                    .to_string(),
            ),
            Error::ErrorIoConnectingToDaemon { address, .. } => Some(format!(
                "is mc_daemon running at {address}? Start it with 'cargo run -p mc_daemon' or 'docker compose up', or pass --address"
            )),
            Error::ErrorLoadingConfigFile(_) => Some(
                "check RUN_MODE (default: dev), config/<RUN_MODE>.toml, config/local.toml and APP__* environment variables"
                    .to_string(),
            ),
            Error::ErrorPBTemplate(_)
            | Error::ErrorConnectingTimeout
            | Error::ErrorDeserializingJson(_)
            | Error::ErrorSendingMessage { .. }
            | Error::ErrorReadingResponse { .. }
            | Error::ErrorConnectionClosed { .. }
            | Error::ErrorDaemonResponse { .. }
            | Error::ErrorUnexpectedResponse { .. }
            | Error::ErrorBuildingLogger(_) => None,
        }
    }
}

/// Motivo concreto por el que `--address` se rechaza. Un motivo por regla.
#[derive(ThisError, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressReason {
    #[error("missing ':' separator (expected host:port)")]
    MissingSeparator,
    #[error("empty host")]
    EmptyHost,
    #[error("port is not a number")]
    PortNotNumber,
    #[error("port out of range 1-65535")]
    PortOutOfRange,
    #[error("missing port (expected host:port or [ipv6]:port)")]
    MissingPort,
    #[error("do not include a scheme such as tcp://, expected host:port")]
    Scheme,
    #[error("IPv6 addresses must be enclosed in brackets, e.g. [::1]:7110")]
    UnbracketedIpv6,
    #[error("missing closing ']' (expected [ipv6]:port)")]
    UnclosedBracket,
    #[error("brackets must contain a valid IPv6 address")]
    BracketNotIpv6,
    #[error(
        "invalid hostname: ASCII letters, digits, '-' and '_' only, dot-separated labels of 1-63 characters not starting or ending with '-', no empty labels or trailing dot, at most 253 characters"
    )]
    InvalidHostname,
    #[error("host contains whitespace")]
    HostWhitespace,
    #[error(
        "numeric host must be a full dotted-decimal IPv4 address (a.b.c.d, no leading zeros or hex)"
    )]
    InvalidIpv4,
    #[error(
        "0.0.0.0 and [::] are listen addresses, not destinations; use 127.0.0.1 to reach a local daemon"
    )]
    BindAddress,
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    fn io_err() -> Error {
        Error::ErrorIoConnectingToDaemon {
            address: "127.0.0.1:7110".into(),
            source: io::Error::new(io::ErrorKind::ConnectionRefused, "refused-xyz"),
        }
    }

    fn json_err() -> Error {
        Error::ErrorDeserializingJson(serde_json::from_str::<serde_json::Value>("x").unwrap_err())
    }

    #[test]
    fn exit_code_is_2_only_for_invalid_address() {
        let addr = Error::ErrorInvalidAddress {
            value: "foo".into(),
            reason: AddressReason::MissingSeparator,
        };
        assert_eq!(addr.exit_code(), EXIT_USAGE);
        assert_eq!(io_err().exit_code(), EXIT_FAILURE);
        assert_eq!(json_err().exit_code(), EXIT_FAILURE);
        let closed = Error::ErrorConnectionClosed {
            address: "a:1".into(),
        };
        assert_eq!(closed.exit_code(), EXIT_FAILURE);
    }

    #[test]
    fn connection_hint_contains_address() {
        let hint = io_err().hint().expect("hint");
        assert!(hint.contains("127.0.0.1:7110"), "{hint}");
    }

    #[test]
    fn errors_without_clear_fix_have_no_hint() {
        assert!(json_err().hint().is_none());
        let closed = Error::ErrorConnectionClosed {
            address: "a:1".into(),
        };
        assert!(closed.hint().is_none());
        let read = Error::ErrorReadingResponse {
            address: "a:1".into(),
            source: tokio_util::codec::LinesCodecError::MaxLineLengthExceeded,
        };
        assert!(read.hint().is_none());
    }

    #[test]
    fn message_does_not_repeat_its_source() {
        let e = io_err();
        assert!(!e.to_string().contains("refused-xyz"), "{e}");
    }

    #[test]
    fn invalid_address_message_is_lowercase_and_quotes_value() {
        let e = Error::ErrorInvalidAddress {
            value: "foo".into(),
            reason: AddressReason::MissingSeparator,
        };
        let m = e.to_string();
        assert!(m.contains("'foo'"), "{m}");
        assert!(m.chars().next().is_some_and(|c| c.is_lowercase()), "{m}");
    }
}

#[cfg(test)]
mod daemon_response_tests {
    use super::*;

    #[test]
    fn daemon_response_shows_only_the_daemon_message() {
        let e = Error::ErrorDaemonResponse {
            message: "boom".into(),
        };
        assert_eq!(e.to_string(), "boom");
        assert_eq!(e.exit_code(), EXIT_FAILURE);
        assert!(e.hint().is_none());
    }
}

#[cfg(test)]
mod unexpected_response_tests {
    use super::*;

    #[test]
    fn unexpected_response_message_exit_code_and_hint() {
        let e = Error::ErrorUnexpectedResponse {
            command: "status",
            got: "op",
        };
        assert_eq!(
            e.to_string(),
            "unexpected response from daemon to 'status': got op payload"
        );
        assert_eq!(e.exit_code(), EXIT_FAILURE);
        assert!(e.hint().is_none());
    }
}
