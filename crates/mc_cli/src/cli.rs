use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "mc")]
#[command(version = "0.1")]
#[command(about = "Cli for mc_server daemon")]
#[command(arg_required_else_help = true)]
pub struct Cli {
    #[arg(short, long)]
    pub verbose: bool,

    #[arg(
        short,
        long,
        value_name = "HOST:PORT",
        help = "Daemon address (host:port). Defaults to the address from config ([client] host/port)"
    )]
    pub address: Option<String>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    Start,
    Stop,
    Status,
    Op {
        #[arg(long)]
        player: String,
        #[arg(long)]
        op: bool,
    },
}
