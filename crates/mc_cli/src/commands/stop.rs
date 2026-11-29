use crate::commands::payload_kind;
use crate::utils::run_task;
use crate::{
    client::TcpClient,
    error::{Error, Result},
};
use colored::Colorize;
use mc_types::tcp::protocol::{ResponsePayload, TcpRequest, TcpResponse};

pub async fn run(address: &str) -> Result<()> {
    let client = TcpClient::new(address);

    let response: TcpResponse = run_task(
        "Stopping server...",
        "Server stopped",
        "Error stopping the server",
        client.send_request(TcpRequest::Stop),
    )
    .await?;

    match response.data {
        ResponsePayload::Simple(msg) => {
            println!("\n");
            println!("  {}", "Minecraft Server Stop".green().bold());
            println!("  {}", "─".repeat(30).dimmed());

            println!("  Server stop: {}", msg.to_string().blue().bold());

            println!("  {}", "─".repeat(30).dimmed());
            println!();
        }
        other => {
            return Err(Error::ErrorUnexpectedResponse {
                command: "stop",
                got: payload_kind(&other),
            });
        }
    }

    Ok(())
}
