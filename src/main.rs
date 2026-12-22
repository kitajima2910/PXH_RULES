use std::process::ExitCode;

use clap::Parser;

use pxh::commands::{dispatch, Cli};
use pxh::error::PxhError;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let cwd = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("Error determining current directory: {err}");
            return ExitCode::FAILURE;
        }
    };

    match dispatch(cli, &cwd, None) {
        Ok(output) => {
            if !output.is_empty() {
                println!("{output}");
            }
            ExitCode::SUCCESS
        }
        Err(PxhError::CheckFailed(out)) => {
            println!("{out}");
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}
