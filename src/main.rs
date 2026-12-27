use std::io::IsTerminal;
use std::process::ExitCode;

use read_it::context::{Context, Environment};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().collect();
    ExitCode::from(read_it::run(
        &args,
        &mut Context {
            environment: Environment(&|name| std::env::var_os(name)),
            // Without one, only absolute paths work, and others are reported as missing.
            working_directory: std::env::current_dir().unwrap_or_default(),
            stdin: &mut std::io::stdin().lock(),
            stdout: &mut std::io::stdout(),
            stderr: &mut std::io::stderr(),
            can_ask: std::io::stdin().is_terminal() & std::io::stderr().is_terminal(),
        },
    ))
}
