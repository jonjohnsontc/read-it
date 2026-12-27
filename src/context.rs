//! Everything the program takes from its surroundings, so that tests can supply it.
//!
//! @ref LLP 0000.008#making-the-code-testable — no test changes the real environment

use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::PathBuf;

/// The environment variables, looked up by name.
pub struct Environment<'a>(pub &'a dyn Fn(&str) -> Option<OsString>);

impl Environment<'_> {
    /// A variable's value. One that is set but empty counts as not set.
    ///
    /// @ref LLP 0000.006#environment-variables
    pub fn get(&self, name: &str) -> Option<OsString> {
        (self.0)(name).filter(|value| !value.is_empty())
    }
}

pub struct Context<'a> {
    pub environment: Environment<'a>,
    pub working_directory: PathBuf,
    pub stdin: &'a mut dyn BufRead,
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
    /// Whether a person can see a question on stderr and answer it on stdin.
    pub can_ask: bool,
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn an_empty_variable_counts_as_not_set() {
        let lookup = |name: &str| match name {
            "EMPTY" => Some(OsString::new()),
            "SET" => Some("x".into()),
            _ => None,
        };
        let environment = Environment(&lookup);
        assert_eq!(environment.get("EMPTY"), None);
        assert_eq!(environment.get("MISSING"), None);
        assert_eq!(environment.get("SET"), Some("x".into()));
    }
}
