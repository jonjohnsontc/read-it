//! What can stop a run, and the exit status each cause gives.

use std::fmt;

use crate::terminal::{escape, escape_lines};

/// Why a run stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A flag, argument or environment variable is not usable.
    Usage(String),
    /// The configuration file is not usable.
    Config(ConfigError),
    /// The input or an output file is not usable.
    File(String),
    /// The user chose not to overwrite a file.
    Declined,
    /// The command is accepted, but the part that does the work does not exist yet.
    NotBuilt(&'static str),
}

/// A problem with a file that `read-it` keeps its settings in.
///
/// @ref LLP 0000.005#errors — the kinds. The rest arrive with the registry
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    Invalid { path: String, reason: String },
    UnsupportedVersion { path: String, version: i64 },
    Io { path: String, reason: String },
}

impl Error {
    /// @ref LLP 0000.006#exit-status
    pub fn exit_code(&self) -> u8 {
        match self {
            Error::Usage(_) => 2,
            _ => 1,
        }
    }
}

impl From<ConfigError> for Error {
    fn from(error: ConfigError) -> Self {
        Error::Config(error)
    }
}

/// Everything taken from outside is escaped here, so callers pass it as it is.
///
/// @ref LLP 0000.007#new-rules — rule 1, terminal output
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Usage(message) | Error::File(message) => f.write_str(&escape(message)),
            Error::Config(error) => error.fmt(f),
            Error::Declined => f.write_str("stopped, and nothing was overwritten"),
            Error::NotBuilt(what) => write!(f, "{what} is not built yet"),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Invalid { path, reason } => {
                write!(
                    f,
                    "{} is not valid: {}",
                    escape(path),
                    escape_lines(reason.trim_end())
                )
            }
            ConfigError::UnsupportedVersion { path, version } => write!(
                f,
                "{} has version {version}, which this version of read-it does not know",
                escape(path)
            ),
            ConfigError::Io { path, reason } => {
                write!(f, "cannot read {}: {}", escape(path), escape(reason))
            }
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn only_a_usage_error_exits_with_2() {
        assert_eq!(Error::Usage(String::new()).exit_code(), 2);
        assert_eq!(Error::File(String::new()).exit_code(), 1);
        assert_eq!(Error::Declined.exit_code(), 1);
        assert_eq!(Error::NotBuilt("this").exit_code(), 1);
    }

    // @ref LLP 0000.007#new-rules — rule 1: outside text cannot send escape sequences
    #[test]
    fn every_message_escapes_outside_text() {
        let bad = || "\u{1b}[2J".to_string();
        let errors = [
            Error::Usage(bad()),
            Error::File(bad()),
            ConfigError::Invalid {
                path: bad(),
                reason: bad(),
            }
            .into(),
            ConfigError::UnsupportedVersion {
                path: bad(),
                version: 2,
            }
            .into(),
            ConfigError::Io {
                path: bad(),
                reason: bad(),
            }
            .into(),
        ];
        for error in errors {
            let message = error.to_string();
            assert!(message.contains("\\u{1b}[2J"), "{message}");
            assert!(!message.contains('\u{1b}'), "{message}");
        }
    }

    #[test]
    fn fixed_messages_say_what_happened() {
        assert_eq!(
            Error::Declined.to_string(),
            "stopped, and nothing was overwritten"
        );
        assert_eq!(
            Error::NotBuilt("`read-it add`").to_string(),
            "`read-it add` is not built yet"
        );
    }
}
