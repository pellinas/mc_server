use crate::commands::payload_kind;
use crate::{
    client::TcpClient,
    error::{Error, Result},
    utils::run_task,
};
use colored::Colorize;
use mc_types::tcp::protocol::{ResponsePayload, TcpRequest, TcpResponse};

pub async fn run(address: &str) -> Result<()> {
    let client = TcpClient::new(address);

    let response: TcpResponse = run_task(
        "Starting server...",
        "Server started successfully",
        "Error starting server",
        client.send_request(TcpRequest::Start),
    )
    .await?;

    match response.data {
        ResponsePayload::Start(start) => {
            println!("\n");
            println!("  {}", "Minecraft Server Online".green().bold());
            println!("  {}", "─".repeat(30).dimmed());

            println!("  {}: {}", "Version".bold(), start.version.cyan());

            let shown = minecraft_address(
                start.public_address.as_deref(),
                address,
                start.minecraft_port,
            );
            println!(
                "  {}: {}",
                MINECRAFT_ADDRESS_LABEL.bold(),
                shown.yellow().bold()
            );

            println!("  {}", "─".repeat(30).dimmed());
            println!(
                "  {}",
                "Add it in Minecraft: Multiplayer > Add Server."
                    .italic()
                    .dimmed()
            );
        }
        other => {
            return Err(Error::ErrorUnexpectedResponse {
                command: "start",
                got: payload_kind(&other),
            });
        }
    }

    Ok(())
}

/// Etiqueta de la dirección que hay que poner en Minecraft.
pub const MINECRAFT_ADDRESS_LABEL: &str = "Connect from Minecraft";

/// Dirección que se muestra para conectarse desde Minecraft.
///
/// Si hay `public_address` se devuelve tal cual (sin validar ni recortar). Si no,
/// `<host con el que se conectó al daemon>:<minecraft_port>`, con las IPv6
/// entre corchetes.
pub fn minecraft_address(
    public_address: Option<&str>,
    daemon_addr: &str,
    minecraft_port: u16,
) -> String {
    if let Some(p) = public_address {
        return p.to_string();
    }
    let host = if daemon_addr.starts_with('[')
        && let Some(end) = daemon_addr.find(']')
    {
        daemon_addr[..=end].to_string()
    } else if let Some((h, _port)) = daemon_addr.rsplit_once(':') {
        if h.contains(':') {
            format!("[{h}]")
        } else {
            h.to_string()
        }
    } else {
        daemon_addr.to_string()
    };
    format!("{host}:{minecraft_port}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_address_shown_verbatim() {
        assert_eq!(
            minecraft_address(Some("mc.example.com"), "127.0.0.1:7110", 25565),
            "mc.example.com"
        );
        assert_eq!(
            minecraft_address(Some("192.168.1.50:25565"), "127.0.0.1:7110", 25565),
            "192.168.1.50:25565"
        );
        assert_eq!(minecraft_address(Some(""), "127.0.0.1:7110", 25565), "");
    }

    #[test]
    fn fallback_uses_daemon_host_and_minecraft_port() {
        let cases = [
            ("127.0.0.1:7110", 25565, "127.0.0.1:25565"),
            ("localhost:7110", 25565, "localhost:25565"),
            ("[::1]:7110", 25565, "[::1]:25565"),
            ("::1:7110", 25565, "[::1]:25565"),
            ("mc_daemon:7110", 25570, "mc_daemon:25570"),
        ];
        for (daemon, port, want) in cases {
            assert_eq!(minecraft_address(None, daemon, port), want, "{daemon}");
        }
    }

    #[test]
    fn label_mentions_minecraft() {
        assert_eq!(MINECRAFT_ADDRESS_LABEL, "Connect from Minecraft");
        assert!(MINECRAFT_ADDRESS_LABEL.contains("Minecraft"));
        assert_ne!(MINECRAFT_ADDRESS_LABEL, "Address");
    }
}
