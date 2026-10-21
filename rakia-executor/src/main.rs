//! The worker's five-command interface. Wire contracts are the SDK schemas, not local structs.
mod contract;
mod guest;
mod runtime;

use clap::{Parser, Subcommand};
use std::{path::PathBuf, process::ExitCode};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Parser)]
#[command(name = "compute-executor", version, about = "Execute a bounded peer stage under ark")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Artifact {
        file: PathBuf,
    },
    Cid {
        file: PathBuf,
    },
    ReceiptPath {
        #[arg(long)]
        root: PathBuf,
        #[arg(long)]
        request_action: String,
    },
    Run {
        #[arg(long)]
        task: PathBuf,
        #[arg(long)]
        binary: PathBuf,
        #[arg(long)]
        dna: PathBuf,
        #[arg(long)]
        root: PathBuf,
        #[arg(long)]
        ark: PathBuf,
        #[arg(long)]
        request_action: String,
        #[arg(long)]
        grant_action: String,
        /// Recover an existing attempt only; print null when no attempt was started.
        #[arg(long)]
        recover_only: bool,
    },
    Cleanup {
        #[arg(long)]
        root: PathBuf,
    },
    /// Internal ark-supervised controller. Never an alternate admission path.
    #[command(hide = true)]
    Guest {
        #[arg(long)]
        directory: PathBuf,
    },
}

fn execute(command: Command) -> Result<()> {
    match command {
        Command::Artifact { file } => println!("{}", contract::artifact(&file)?),
        Command::Cid { file } => println!("{}", contract::cid(&contract::read_json(&file)?)?),
        Command::ReceiptPath { root, request_action } => {
            println!("{}", runtime::receipt_path(&root, &request_action)?.display());
        }
        Command::Run {
            task,
            binary,
            dna,
            root,
            ark,
            request_action,
            grant_action,
            recover_only,
        } => {
            let receipt = runtime::run(
                &task,
                &binary,
                &dna,
                &root,
                &ark,
                &request_action,
                &grant_action,
                recover_only,
            )?;
            println!("{receipt}");
        }
        Command::Cleanup { root } => runtime::cleanup(&root)?,
        Command::Guest { directory } => guest::run(&directory)?,
    }
    Ok(())
}

fn main() -> ExitCode {
    match execute(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("compute-executor: {error}");
            ExitCode::from(2)
        }
    }
}
