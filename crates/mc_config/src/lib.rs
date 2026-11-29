//! Configuration management module.
//!
//! This module implements a **layered configuration architecture** for the Minecraft server management.
//!
//! **Load Priority (from lowest to highest):**
//! 1. **Internal Defaults** (Hardcoded values in Rust `impl Default`).
//! 2. **OS Configuration Directory** (e.g., `~/.config/mc_server/config.toml`).
//! 3. **Environment-specific file** (e.g., `config/dev.toml` or `config/prod.toml`).
//! 4. **Local override file** `config/local.toml` (git-ignored, for personal overrides).
//! 5. **Environment Variables** (Prefix `APP__`, e.g., `APP__SERVER__PORT`).

use crate::error::{Error, Result};
use config::builder::DefaultState;
use config::{Config, ConfigBuilder, Environment, File};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;

pub mod error;

/// Main application configuration.
///
/// Groups all configuration sections required to run and manage
/// the Minecraft server and its auxiliary tools.
#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct McConfig {
    /// Configuration regarding the Java Virtual Machine (JVM).
    #[serde(default)]
    pub java: JavaCfg,

    /// Specific configuration for the game server (directories, jar, eula).
    #[serde(default)]
    pub server: ServerCfg,

    /// Address the CLI connects to (`mc status`, `mc start`...). It does not
    /// affect where the daemon listens: see [`DaemonCfg::bind`].
    #[serde(default)] // Added serde default here for consistency
    pub client: ClientCfg,

    /// Daemon-level operational policy.
    #[serde(default)]
    pub daemon: DaemonCfg,
}

/// Java execution configuration options.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JavaCfg {
    /// Path to the java executable (e.g., "/usr/bin/java" or simply "java").
    pub path: String,
    /// Initial memory allocation (flag -Xms).
    pub xms: String,
    /// Maximum memory allocation (flag -Xmx).
    pub xmx: String,
    /// Additional arguments for the JVM (e.g., Garbage Collector flags).
    #[serde(default)]
    pub extra_args: Vec<String>,
}

impl Default for JavaCfg {
    fn default() -> Self {
        Self {
            path: "java".to_string(),
            xms: "1G".to_string(),
            xmx: "2G".to_string(),
            extra_args: vec![],
        }
    }
}

/// Minecraft server operational options.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ServerCfg {
    /// Minecraft version.
    /// Defaults to `1.21.10`
    pub version: String,
    /// Root directory where server files are hosted.
    /// Defaults to `runtime/server`.
    pub working_dir: PathBuf,
    /// Name of the server .jar file (e.g., "server.jar").
    pub jar: PathBuf,
    /// If `true`, adds the `-nogui` flag at startup.
    #[serde(default)]
    pub nogui: bool,
    /// If `true`, automatically accepts Mojang's EULA by writing to the eula.txt file.
    #[serde(default)]
    pub auto_eula: bool,
    /// Minecraft server host used by the readiness TCP healthcheck.
    /// Defaults to `127.0.0.1`.
    #[serde(default = "default_healthcheck_host")]
    pub healthcheck_host: String,
    /// Minecraft server port used by the readiness TCP healthcheck.
    /// Defaults to `25565`.
    #[serde(default = "default_healthcheck_port")]
    pub healthcheck_port: u16,
    /// Address players type in Minecraft to join (e.g. `mc.example.com` or
    /// `192.168.1.50:25565`). Free text, not validated: `mc start` shows it
    /// as is. The daemon reads it and sends it in the `Start` response. If
    /// missing, the CLI shows `<daemon host>:<healthcheck_port>`.
    #[serde(default)]
    pub public_address: Option<String>,
}

fn default_healthcheck_host() -> String {
    "127.0.0.1".to_string()
}

fn default_healthcheck_port() -> u16 {
    25565
}

impl Default for ServerCfg {
    fn default() -> Self {
        Self {
            version: "1.21.10".to_string(),
            working_dir: PathBuf::from("runtime/server"),
            jar: PathBuf::from("server.jar"),
            nogui: true,
            auto_eula: false,
            healthcheck_host: default_healthcheck_host(),
            healthcheck_port: default_healthcheck_port(),
            public_address: None,
        }
    }
}

impl ServerCfg {
    /// `host:port` string consumed by the readiness probe's TCP healthcheck.
    pub fn healthcheck_addr(&self) -> String {
        format!("{}:{}", self.healthcheck_host, self.healthcheck_port)
    }
}

/// Where the CLI connects to reach the daemon.
///
/// Only the CLI reads it. The daemon listens on [`DaemonCfg::bind`].
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClientCfg {
    /// Daemon host the CLI connects to (e.g., "127.0.0.1" or "mc_daemon").
    pub host: String,
    /// Daemon port the CLI connects to. Defaults to 7110.
    pub port: u16,
}

impl Default for ClientCfg {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 7110,
        }
    }
}

impl ClientCfg {
    /// Returns the complete socket address as a string (e.g., "127.0.0.1:7110").
    pub fn get_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Daemon-level options that are not tied to a specific subsystem.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DaemonCfg {
    /// Address the daemon **listens** on (e.g. `0.0.0.0:7110` in Docker).
    /// Format `ip:port`, or `[ipv6]:port` for IPv6; hostnames are not
    /// accepted. Defaults to `127.0.0.1:7110`.
    #[serde(default = "default_bind")]
    pub bind: SocketAddr,
    /// Policy when an orphan JVM is detected on daemon startup.
    #[serde(default)]
    pub orphan_policy: OrphanPolicy,
    /// Seconds to wait for `Starting → Running` before escalating to force-kill.
    /// Defaults to `120`.
    #[serde(default = "default_start_timeout_secs")]
    pub start_timeout_secs: u64,
    /// Seconds to wait for `Stopping → Stopped` before escalating to force-kill.
    /// Defaults to `60`.
    #[serde(default = "default_stop_timeout_secs")]
    pub stop_timeout_secs: u64,
    /// Seconds to wait for the JVM to die after a force-kill before giving up.
    /// Defaults to `5`.
    #[serde(default = "default_force_kill_timeout_secs")]
    pub force_kill_timeout_secs: u64,
}

fn default_bind() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 7110))
}

fn default_start_timeout_secs() -> u64 {
    120
}

fn default_stop_timeout_secs() -> u64 {
    60
}

fn default_force_kill_timeout_secs() -> u64 {
    5
}

impl Default for DaemonCfg {
    fn default() -> Self {
        Self {
            bind: default_bind(),
            orphan_policy: OrphanPolicy::default(),
            start_timeout_secs: default_start_timeout_secs(),
            stop_timeout_secs: default_stop_timeout_secs(),
            force_kill_timeout_secs: default_force_kill_timeout_secs(),
        }
    }
}

/// What to do when the daemon starts and finds a pidfile pointing at a live JVM.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OrphanPolicy {
    /// Refuse to start; print the orphan PID and exit. Safe default for prod.
    #[default]
    Refuse,
    /// Kill the orphan (SIGTERM with grace period, escalating to SIGKILL) and
    /// continue. Pragmatic for dev.
    Kill,
}

impl McConfig {
    /// Initializes and loads the configuration by merging multiple sources.
    ///
    /// # Load Strategy
    /// 1. **Internal Defaults**: Loads hardcoded values from `impl Default`.
    /// 2. **Dotenv**: Loads variables from `.env` if it exists.
    /// 3. **System**: Searches for configuration in the standard user directory.
    ///    - Linux: `~/.config/mc_server/config.{toml|...}`
    ///    - Windows: `%APPDATA%\pllinas\mc_server\config.{toml|...}`
    ///    - macOS: `~/Library/Application Support/pllinas.mc_server/config.{toml|...}`
    /// 4. **Run Mode**: Based on the `RUN_MODE` environment variable (default: "dev").
    ///    - Loads `config/{RUN_MODE}.{toml|...}` (e.g., `config/dev.toml`).
    /// 5. **Local**: Loads `config/local.{toml|...}` (usually git-ignored).
    /// 6. **Environment Variables**: Overrides values using the `APP` prefix.
    ///    - E.g., `APP__SERVER__PORT` overrides `server.port`.
    ///
    /// # Errors
    /// Returns a `crate::error::Error` if there are syntax issues in the files
    /// or incorrect data types.
    pub fn new() -> Result<Self> {
        dotenvy::dotenv().ok();
        let run_mode = std::env::var("RUN_MODE").unwrap_or_else(|_| "dev".to_string());

        // Define standard OS paths
        // Linux: ~/.config/mc_server
        // Windows: Roaming/pllinas/mc_server
        let project_dir = ProjectDirs::from("", "pllinas", "mc_server");

        // Layer 1: Internal Defaults (Hardcoded)
        let mut builder = defaults_builder()?;

        // Layer 2: OS System Configuration
        if let Some(proj_dirs) = project_dir {
            let config_path = proj_dirs.config_dir().join("config");
            builder = builder.add_source(File::from(config_path).required(false));
        };

        builder = builder
            // Layer 3: Run Mode (dev, prod, etc.)
            .add_source(File::with_name(&format!("config/{}", run_mode)).required(false))
            // Layer 4: Local Overrides
            .add_source(File::with_name("config/local").required(false))
            // Layer 5: Environment Variables
            .add_source(env_source());

        let s = builder.build()?;
        s.try_deserialize().map_err(Error::from)
    }
}

/// Layer 1: hardcoded defaults.
fn defaults_builder() -> Result<ConfigBuilder<DefaultState>> {
    let default_config = Config::try_from(&McConfig::default()).map_err(Error::from)?;
    Ok(Config::builder().add_source(default_config))
}

/// Last layer: `APP__SECTION__KEY` environment variables.
fn env_source() -> Environment {
    Environment::with_prefix("APP").separator("__")
}

/// Defaults + in-memory TOML + simulated environment, without touching
/// the filesystem or the real environment.
#[cfg(test)]
fn from_layers(toml: &str, env: config::Map<String, String>) -> Result<McConfig> {
    let s = defaults_builder()?
        .add_source(File::from_str(toml, config::FileFormat::Toml))
        .add_source(env_source().source(Some(env)))
        .build()?;
    s.try_deserialize().map_err(Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(e: &dyn std::error::Error) -> String {
        let mut out = e.to_string();
        let mut cur = e.source();
        while let Some(s) = cur {
            out.push_str(" | ");
            out.push_str(&s.to_string());
            cur = s.source();
        }
        out
    }

    fn env(pairs: &[(&str, &str)]) -> config::Map<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn addr(s: &str) -> SocketAddr {
        s.parse().expect("test addr")
    }

    #[test]
    fn bind_defaults_when_missing() {
        let want = SocketAddr::from(([127, 0, 0, 1], 7110));
        assert_eq!(McConfig::default().daemon.bind, want);
        assert_eq!(from_layers("", env(&[])).unwrap().daemon.bind, want);
        let c = from_layers("[daemon]\norphan_policy = \"kill\"\n", env(&[])).unwrap();
        assert_eq!(c.daemon.bind, want);
    }

    #[test]
    fn invalid_bind_fails_naming_the_key() {
        for v in ["0.0.0.0", "abc:7110", "::1:7110"] {
            let err = from_layers(&format!("[daemon]\nbind = \"{v}\"\n"), env(&[])).expect_err(v);
            assert!(chain(&err).contains("daemon.bind"), "{v}: {}", chain(&err));
        }
        let err = from_layers("", env(&[("APP__DAEMON__BIND", "abc:7110")])).unwrap_err();
        assert!(chain(&err).contains("daemon.bind"), "{}", chain(&err));
    }

    #[test]
    fn valid_bind_forms() {
        for v in ["[::1]:7110", "0.0.0.0:7110"] {
            let c = from_layers(&format!("[daemon]\nbind = \"{v}\"\n"), env(&[])).unwrap();
            assert_eq!(c.daemon.bind, addr(v));
        }
        let c = from_layers("", env(&[("APP__DAEMON__BIND", "0.0.0.0:7110")])).unwrap();
        assert_eq!(c.daemon.bind, addr("0.0.0.0:7110"));
    }

    #[test]
    fn checked_in_config_files_load() {
        let prod = from_layers(include_str!("../../../config/prod.toml"), env(&[])).unwrap();
        assert_eq!(prod.daemon.bind, addr("0.0.0.0:7110"));
        assert_eq!(prod.client.host, "127.0.0.1");
        let dev = from_layers(include_str!("../../../config/dev.toml"), env(&[])).unwrap();
        assert_eq!(dev.daemon.bind, addr("127.0.0.1:7110"));
    }

    #[test]
    fn public_address_default_and_override() {
        assert!(ServerCfg::default().public_address.is_none());
        assert!(
            from_layers("", env(&[]))
                .unwrap()
                .server
                .public_address
                .is_none()
        );
        let want = Some("mc.example.com".to_string());
        let c = from_layers("[server]\npublic_address = \"mc.example.com\"\n", env(&[])).unwrap();
        assert_eq!(c.server.public_address, want);
        let c = from_layers(
            "",
            env(&[("APP__SERVER__PUBLIC_ADDRESS", "mc.example.com")]),
        )
        .unwrap();
        assert_eq!(c.server.public_address, want);
    }
}
