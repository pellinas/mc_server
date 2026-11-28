use crate::error::{Error, Result};
use futures::{SinkExt, StreamExt};
use mc_types::tcp::protocol::TcpResponse;
use serde::Serialize;
use tokio::net::TcpStream;
use tokio_util::codec::{Framed, LinesCodec};
use tracing::{debug, error, info, warn};

pub struct TcpClient {
    address: String,
}

impl TcpClient {
    pub fn new(address: &str) -> Self {
        Self {
            address: address.to_string(),
        }
    }

    pub async fn send_request<R>(&self, request: R) -> Result<TcpResponse>
    where
        R: Serialize + std::fmt::Debug,
    {
        debug!("Attempting to establish TCP connection");
        let stream = TcpStream::connect(&self.address).await.map_err(|source| {
            Error::ErrorIoConnectingToDaemon {
                address: self.address.clone(),
                source,
            }
        })?;
        info!("Connection established successfully");
        let mut framed = Framed::new(stream, LinesCodec::new());

        debug!(payload = ?request, "Sending request payload");
        let req_json = serde_json::to_string(&request)?;

        framed
            .send(req_json)
            .await
            .map_err(|source| Error::ErrorSendingMessage {
                address: self.address.clone(),
                source,
            })?;
        debug!("Waiting for response...");

        if let Some(result) = framed.next().await {
            match result {
                Ok(line) => {
                    let response: TcpResponse = serde_json::from_str(&line)?;
                    if !response.success {
                        warn!(
                            msg = ?response.error,
                            "Server processed request but returned failure status"
                        );
                        return Err(Error::ErrorDaemonResponse {
                            message: daemon_message(response.error),
                        });
                    }
                    info!("Request processed successfully");
                    Ok(response)
                }
                Err(e) => {
                    error!(error = %e, "Network error while reading frame");
                    Err(Error::ErrorReadingResponse {
                        address: self.address.clone(),
                        source: e,
                    })
                }
            }
        } else {
            warn!("Connection closed by remote peer unexpectedly");
            Err(Error::ErrorConnectionClosed {
                address: self.address.clone(),
            })
        }
    }
}

/// Mensaje del daemon recortado; si falta o esta vacio, un texto por defecto.
fn daemon_message(error: Option<String>) -> String {
    match error.as_deref().map(str::trim) {
        Some(m) if !m.is_empty() => m.to_string(),
        _ => "daemon reported a failure without details".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::daemon_message;

    const DEFAULT: &str = "daemon reported a failure without details";

    #[test]
    fn daemon_message_defaults_when_missing_or_blank() {
        assert_eq!(daemon_message(None), DEFAULT);
        assert_eq!(daemon_message(Some("  ".into())), DEFAULT);
    }

    #[test]
    fn daemon_message_is_trimmed() {
        assert_eq!(daemon_message(Some(" x ".into())), "x");
    }
}
