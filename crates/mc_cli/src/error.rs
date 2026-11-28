use thiserror::Error as ThisError;

#[derive(ThisError, Debug)]
pub enum Error {
    #[error("UX Template error")]
    ErrorPBTemplate(#[from] indicatif::style::TemplateError),
    #[error("Error trying to load config file")]
    ErrorLoadingConfigFile(#[from] mc_config::error::Error),
    #[error("Io Error connecting to daemon {0}")]
    ErrorIoConnectingToDaemon(#[from] std::io::Error),
    #[error("Timeout error connecting to daemon")]
    ErrorConnectingTimeout,
    #[error("Error deserializing JSON: {0}")]
    ErrorDeserializingJson(#[from] serde_json::Error),
    #[error("Error sending message: {0}")]
    ErrorSendingMessage(#[from] tokio_util::codec::LinesCodecError),
    #[error("Error building the logger: {0}")]
    ErrorBuildingLogger(#[from] tracing::subscriber::SetGlobalDefaultError),
    #[error("Invalid daemon address '{value}': {reason}")]
    ErrorInvalidAddress {
        value: String,
        reason: AddressReason,
    },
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
