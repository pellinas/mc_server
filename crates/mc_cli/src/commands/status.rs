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
        "Getting status...",
        "Status received",
        "Error getting status",
        client.send_request(TcpRequest::Status),
    )
    .await?;

    match response.data {
        ResponsePayload::Status(status) => {
            println!("\n");
            println!("  {}", "Minecraft Server Status".green().bold());
            println!("  {}", "─".repeat(30).dimmed());

            println!("  Server status: {}", status.to_string().blue().bold());

            println!("  {}", "─".repeat(30).dimmed());
            println!();
        }
        other => {
            return Err(Error::ErrorUnexpectedResponse {
                command: "status",
                got: payload_kind(&other),
            });
        }
    }

    Ok(())
}
