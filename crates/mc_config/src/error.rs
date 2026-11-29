use thiserror::Error as ThisError;

#[derive(Debug, ThisError)]
pub enum Error {
    #[error("failed to build config")]
    ErrorBuildingConfigFile(#[from] config::ConfigError),
}

pub type Result<T> = std::result::Result<T, Error>;
