//! `config.toml`: where it is, and reading it.
//!
//! @ref LLP 0000.006#configuration-file

use std::io::{ErrorKind, Read};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::cli::BackendName;
use crate::context::Environment;
use crate::error::ConfigError;
use crate::files::open_regular;

/// The version of the file's format that this program knows.
const VERSION: i64 = 1;

/// Far more than a settings file needs, and small enough to hold in memory.
///
/// @ref LLP 0000.007#new-rules — rule 5, everything read has a size limit
const MAX_BYTES: u64 = 1_000_000;

/// The `[defaults]` table. What is absent falls back to the built-in default.
#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Defaults {
    pub ocr: Option<BackendName>,
    pub audio: Option<BackendName>,
    pub bitrate: Option<NonZeroU32>,
    pub strict: Option<bool>,
    pub notice: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contents {
    #[serde(rename = "version")]
    _version: i64,
    #[serde(default)]
    defaults: Defaults,
}

/// Read by itself first, because a newer file may have keys this program rejects.
#[derive(Deserialize)]
struct VersionOnly {
    version: Option<i64>,
}

/// Reads the configuration file. Having none is normal, unless the user named one.
pub fn load(environment: &Environment) -> Result<Defaults, ConfigError> {
    if let Some(path) = environment.get("READ_IT_CONFIG") {
        let path = PathBuf::from(path);
        return match read(&path) {
            Ok(text) => parse(&path, &text),
            Err(error) => Err(io_error(&path, &error)),
        };
    }
    let Some(path) = directory(environment).map(|directory| directory.join("config.toml")) else {
        return Ok(Defaults::default());
    };
    match read(&path) {
        Ok(text) => parse(&path, &text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Defaults::default()),
        Err(error) => Err(io_error(&path, &error)),
    }
}

/// The folder that holds the settings, or `None` if the environment names none.
///
/// A relative path is ignored: it would make `read-it` look in the current
/// directory, where a downloaded folder could redirect the user's documents.
fn directory(environment: &Environment) -> Option<PathBuf> {
    let absolute = |name| {
        environment
            .get(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    #[cfg(windows)]
    let base = absolute("APPDATA");
    #[cfg(not(windows))]
    let base =
        absolute("XDG_CONFIG_HOME").or_else(|| absolute("HOME").map(|home| home.join(".config")));
    base.map(|base| base.join("read-it"))
}

fn read(path: &Path) -> std::io::Result<String> {
    let mut text = String::new();
    open_regular(path)?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > MAX_BYTES {
        return Err(std::io::Error::new(
            ErrorKind::FileTooLarge,
            "the file is over 1 MB",
        ));
    }
    Ok(text)
}

fn parse(path: &Path, text: &str) -> Result<Defaults, ConfigError> {
    let version = match toml::from_str::<VersionOnly>(text) {
        Ok(VersionOnly {
            version: Some(version),
        }) => version,
        Ok(_) => return Err(invalid(path, "it needs a line `version = 1`".to_string())),
        Err(error) => return Err(invalid(path, describe(text, &error))),
    };
    if version > VERSION {
        return Err(ConfigError::UnsupportedVersion {
            path: name(path),
            version,
        });
    }
    if version < 1 {
        return Err(invalid(path, format!("there is no version {version}")));
    }
    match toml::from_str::<Contents>(text) {
        Ok(contents) => Ok(contents.defaults),
        Err(error) => Err(invalid(path, describe(text, &error))),
    }
}

/// Says what is wrong on one line, so that a key cannot pass for a line of its own.
fn describe(text: &str, error: &toml::de::Error) -> String {
    let start = error.span().unwrap_or_default().start;
    let index = text
        .bytes()
        .take(start)
        .filter(|byte| *byte == b'\n')
        .count();
    let line: String = text
        .lines()
        .nth(index)
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect();
    format!("line {}, '{}': {}", index + 1, line.trim(), error.message())
}

fn invalid(path: &Path, reason: String) -> ConfigError {
    ConfigError::Invalid {
        path: name(path),
        reason,
    }
}

fn io_error(path: &Path, error: &std::io::Error) -> ConfigError {
    ConfigError::Io {
        path: name(path),
        reason: error.to_string(),
    }
}

fn name(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::ffi::OsString;
    use std::fs;

    use proptest::prelude::*;

    use super::*;

    #[cfg(windows)]
    const BASE: &str = "APPDATA";
    #[cfg(not(windows))]
    const BASE: &str = "XDG_CONFIG_HOME";

    fn load_with(variables: &[(&str, &Path)]) -> Result<Defaults, ConfigError> {
        let lookup = |name: &str| {
            variables
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| OsString::from(v.as_os_str()))
        };
        load(&Environment(&lookup))
    }

    fn parse_text(text: &str) -> Result<Defaults, ConfigError> {
        parse(Path::new("config.toml"), text)
    }

    fn reason(text: &str) -> String {
        match parse_text(text).unwrap_err() {
            ConfigError::Invalid { reason, .. } => reason,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_key_is_read() {
        let defaults = parse_text(
            "version = 1\n[defaults]\nocr = \"o\"\naudio = \"a\"\n\
             bitrate = 96000\nstrict = true\nnotice = false\n",
        );
        assert_eq!(
            defaults,
            Ok(Defaults {
                ocr: Some("o".parse().unwrap()),
                audio: Some("a".parse().unwrap()),
                bitrate: NonZeroU32::new(96000),
                strict: Some(true),
                notice: Some(false),
            })
        );
        assert_eq!(parse_text("version = 1"), Ok(Defaults::default()));
    }

    // @ref LLP 0000.006#configuration-file — an unknown key is an error that names the key
    #[test]
    fn an_unknown_key_is_named_with_its_line() {
        let reason = reason("version = 1\n[defaults]\nbitrat = 1\n");
        assert!(
            reason.contains("bitrat") && reason.contains("line 3"),
            "{reason}"
        );
    }

    #[test]
    fn a_missing_version_says_what_to_add() {
        assert!(reason("[defaults]\nstrict = true").contains("version = 1"));
    }

    #[test]
    fn a_bad_value_is_shown_with_its_key() {
        let reason = reason("version = 1\n[defaults]\nbitrate = 0\n");
        assert!(reason.starts_with("line 3, 'bitrate = 0': "), "{reason}");
    }

    // @ref LLP 0000.007#new-rules — rule 1: a key cannot forge a line of output
    #[test]
    fn a_line_break_in_a_key_is_escaped() {
        let error = parse_text("version = 1\n\"x\\nerror: forged\" = 1")
            .unwrap_err()
            .to_string();
        assert!(error.contains("forged") && !error.contains('\n'), "{error}");
    }

    // Stands in for a pipe, which would hang a test that reached it.
    #[cfg(unix)]
    #[test]
    fn a_device_is_refused() {
        let error = load_with(&[("READ_IT_CONFIG", Path::new("/dev/null"))]).unwrap_err();
        assert!(error.to_string().contains("not a regular file"), "{error}");
    }

    #[test]
    fn bad_values_are_invalid() {
        for text in [
            "",
            "version = \"1\"",
            "version = 0",
            "version = 1\nother = 2",
            "version = 1\n[defaults]\nbitrate = 0",
            "version = 1\n[defaults]\nocr = \"Not Valid\"",
            "not toml",
        ] {
            reason(text);
        }
    }

    #[test]
    fn a_newer_version_is_reported_before_its_unknown_keys() {
        assert_eq!(
            parse_text("version = 2\nnew = true"),
            Err(ConfigError::UnsupportedVersion {
                path: "config.toml".into(),
                version: 2
            })
        );
    }

    #[test]
    fn the_usual_file_is_found_and_optional() {
        let base = tempfile::tempdir().unwrap();
        assert_eq!(load_with(&[(BASE, base.path())]), Ok(Defaults::default()));
        fs::create_dir(base.path().join("read-it")).unwrap();
        fs::write(
            base.path().join("read-it/config.toml"),
            "version = 1\ndefaults.strict = true",
        )
        .unwrap();
        assert_eq!(
            load_with(&[(BASE, base.path())]).unwrap().strict,
            Some(true)
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn home_is_used_without_xdg_config_home() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join(".config/read-it")).unwrap();
        fs::write(
            home.path().join(".config/read-it/config.toml"),
            "version = 9",
        )
        .unwrap();
        assert!(load_with(&[("HOME", home.path())]).is_err());
    }

    // @ref LLP 0000.006#configuration-file — never read from the current directory
    #[test]
    fn a_relative_folder_is_ignored() {
        let lookup = |_: &str| Some(OsString::from("."));
        assert_eq!(directory(&Environment(&lookup)), None);
        assert_eq!(load_with(&[]), Ok(Defaults::default()));
    }

    #[test]
    fn an_unreadable_usual_file_is_an_error() {
        let base = tempfile::tempdir().unwrap();
        fs::create_dir_all(base.path().join("read-it/config.toml")).unwrap();
        assert!(matches!(
            load_with(&[(BASE, base.path())]),
            Err(ConfigError::Io { .. })
        ));
    }

    #[test]
    fn a_named_file_replaces_the_usual_one_and_must_exist() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mine.toml");
        let named = [("READ_IT_CONFIG", path.as_path())];
        assert!(matches!(load_with(&named), Err(ConfigError::Io { .. })));
        fs::write(&path, "version = 1\ndefaults.notice = false").unwrap();
        assert_eq!(load_with(&named).unwrap().notice, Some(false));
    }

    // @ref LLP 0000.007#new-rules — rule 5, everything read has a size limit
    #[test]
    fn a_huge_file_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("huge.toml");
        let text = format!("version = 1\n{}", " ".repeat(MAX_BYTES as usize - 12));
        fs::write(&path, &text).unwrap();
        assert!(load_with(&[("READ_IT_CONFIG", &path)]).is_ok());
        fs::write(&path, text + " ").unwrap();
        let error = load_with(&[("READ_IT_CONFIG", &path)]).unwrap_err();
        assert!(error.to_string().contains("over 1 MB"));
    }

    #[test]
    fn text_that_is_not_utf_8_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bad.toml");
        fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(matches!(
            load_with(&[("READ_IT_CONFIG", &path)]),
            Err(ConfigError::Io { .. })
        ));
    }

    // @ref LLP 0000.008#what-must-be-tested-beyond-coverage — parsers never panic
    proptest! {
        #[test]
        fn any_text_gives_a_value_or_an_error(text in "(version = [0-3]\n)?\\PC*(\n\\[defaults\\]\n[a-z]{0,8} = \\PC*)?") {
            let _ = parse_text(&text);
        }
    }
}
