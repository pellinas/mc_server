use std::io::Write;
use std::process::ExitCode;

use clap::{CommandFactory, Parser};

use mc_cli::{
    address::resolve_address,
    cli::{Cli, Commands},
    commands,
    error::{EXIT_USAGE, Result},
    report,
};
use mc_config::McConfig;
use tracing::{Level, debug};
use tracing_subscriber::FmtSubscriber;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();

    // `mc -v` o `mc -a x` sin subcomando: ayuda en stderr, antes de cargar la config.
    let Some(command) = cli.command else {
        let help = Cli::command().render_help();
        let _ = write!(std::io::stderr(), "{help}");
        return ExitCode::from(EXIT_USAGE);
    };

    match run(cli.verbose, cli.address.as_deref(), command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            report::print_report(&e);
            ExitCode::from(e.exit_code())
        }
    }
}

async fn run(verbose: bool, address: Option<&str>, command: Commands) -> Result<()> {
    if verbose {
        debug!("Logger initialized in DEBUG mode");
        let subscriber = FmtSubscriber::builder()
            .with_max_level(Level::DEBUG)
            .without_time()
            .with_target(false)
            .finish();

        tracing::subscriber::set_global_default(subscriber)?;
    }

    let cfg = McConfig::new()?;

    let addr = resolve_address(address, &cfg.client)?;
    match command {
        Commands::Start => commands::start::run(&addr).await?,
        Commands::Stop => commands::stop::run(&addr).await?,
        Commands::Status => commands::status::run(&addr).await?,
        Commands::Op { player, op } => commands::op::run(&addr, player, op).await?,
    }

    Ok(())
}
