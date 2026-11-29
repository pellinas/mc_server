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

            let full_addr = start.address.to_string();
            println!("  {}: {}", "Address".bold(), full_addr.yellow().bold());

            println!("  {}", "─".repeat(30).dimmed());
            println!("  {}", "You can connect now.".italic().dimmed());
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
