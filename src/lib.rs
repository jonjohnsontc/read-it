//! `read-it` turns a PDF paper into markdown and a narrated MP3.
//!
//! @ref LLP 0000#architecture — the CLI entrypoint calls the models and saves what they return

#![forbid(unsafe_code)]
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]

pub mod cli;
pub mod config;
pub mod context;
pub mod error;
mod files;
pub mod limits;
pub mod preflight;
pub mod settings;
pub mod terminal;

use std::convert::Infallible;
use std::ffi::OsString;
use std::path::Path;

use cli::{Command, Invocation, RunOptions};
use context::Context;
use error::Error;
use settings::Settings;

/// Runs the program and returns its exit status. `args` starts with the program's name.
///
/// @ref LLP 0000.006#exit-status
pub fn run(args: &[OsString], context: &mut Context) -> u8 {
    let result = match cli::parse(args) {
        Ok(Invocation::Run { input, options }) => convert(&input, *options, context),
        Ok(Invocation::Command(command)) => Err(Error::NotBuilt(name(&command))),
        // Nothing useful can be done if the terminal has gone away, here or below.
        Err(message) if message.is_error => {
            let _ = context.stderr.write_all(message.text.as_bytes());
            return 2;
        }
        Err(message) => {
            let _ = context.stdout.write_all(message.text.as_bytes());
            return 0;
        }
    };
    // Until a run can succeed, there is nothing here but the error.
    let Err(error) = result;
    let _ = writeln!(context.stderr, "error: {error}");
    error.exit_code()
}

/// Makes every check that needs no network, which is as far as a run goes for now.
///
/// @ref LLP 0000.002#refresh-before-each-run — these checks come before the notice
fn convert(input: &Path, options: RunOptions, context: &mut Context) -> Result<Infallible, Error> {
    let file = config::load(&context.environment)?;
    let settings = Settings::combine(options, &context.environment, file)?;
    preflight::check(input, &settings, context)?;
    Err(Error::NotBuilt(
        "the input and settings are fine, but converting and narrating",
    ))
}

fn name(command: &Command) -> &'static str {
    match command {
        Command::Setup => "`read-it setup`",
        Command::Add(_) => "`read-it add`",
        Command::List => "`read-it list`",
        Command::Remove { .. } => "`read-it remove`",
        Command::Refresh { .. } => "`read-it refresh`",
    }
}
