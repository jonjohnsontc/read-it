//! The settings of one run, after flags, variables, the file and defaults are combined.

use std::num::NonZeroU32;
use std::path::PathBuf;

use crate::cli::{BackendName, ProviderOption, RunOptions};
use crate::config::Defaults;
use crate::context::Environment;
use crate::error::Error;
use crate::limits::Limits;

/// @ref LLP 0000.005#preconfigured-backends
const OCR_BACKEND: &str = "openrouter-ocr";
const AUDIO_BACKEND: &str = "openrouter-audio";

/// A guess for mono speech, until the listening test settles it.
/// @ref LLP 0000.006#open-questions
const BITRATE: NonZeroU32 = NonZeroU32::new(64_000).unwrap();

#[derive(Debug)]
pub struct Settings {
    pub ocr: Backend,
    pub audio: Backend,
    pub voice: Option<String>,
    pub style: Option<String>,
    pub bitrate: NonZeroU32,
    pub strict: bool,
    /// Whether to say which provider is being queried.
    pub notice: bool,
    pub quiet: bool,
    pub verbose: bool,
    pub force: bool,
    pub output_text: Option<PathBuf>,
    pub output_audio: Option<PathBuf>,
    pub limits: Limits,
}

/// The backend to use for one step, and the extra arguments given for it.
#[derive(Debug, PartialEq, Eq)]
pub struct Backend {
    pub name: String,
    pub options: Vec<ProviderOption>,
}

impl Settings {
    /// @ref LLP 0000.006#precedence — flag, then variable, then file, then default
    pub fn combine(
        options: RunOptions,
        environment: &Environment,
        file: Defaults,
    ) -> Result<Self, Error> {
        let limits = Limits::read(&options, environment)?;
        let strict = options.strict().or(file.strict).unwrap_or(false);
        check_options("--ocr-option", &options.ocr_options)?;
        check_options("--audio-option", &options.audio_options)?;
        let ocr = backend(
            options.ocr_backend,
            "READ_IT_OCR_BACKEND",
            environment,
            file.ocr,
        )?;
        let audio = backend(
            options.audio_backend,
            "READ_IT_AUDIO_BACKEND",
            environment,
            file.audio,
        )?;
        Ok(Settings {
            ocr: Backend {
                name: ocr.unwrap_or(OCR_BACKEND.to_string()),
                options: options.ocr_options,
            },
            audio: Backend {
                name: audio.unwrap_or(AUDIO_BACKEND.to_string()),
                options: options.audio_options,
            },
            voice: options.voice,
            style: options.style,
            bitrate: options.bitrate.or(file.bitrate).unwrap_or(BITRATE),
            strict,
            notice: file.notice.unwrap_or(true) && !options.quiet,
            quiet: options.quiet,
            verbose: options.verbose,
            force: options.force,
            output_text: options.output_text,
            output_audio: options.output_audio,
            limits,
        })
    }
}

fn backend(
    flag: Option<BackendName>,
    variable: &str,
    environment: &Environment,
    file: Option<BackendName>,
) -> Result<Option<String>, Error> {
    if let Some(name) = flag {
        return Ok(Some(name.to_string()));
    }
    match environment.get(variable) {
        Some(text) => match text.to_string_lossy().parse::<BackendName>() {
            Ok(name) => Ok(Some(name.to_string())),
            Err(reason) => Err(Error::Usage(format!("{variable}: {reason}"))),
        },
        None => Ok(file.map(|name| name.to_string())),
    }
}

/// @ref LLP 0000.006#validation — the same key given twice is an error
fn check_options(flag: &str, options: &[ProviderOption]) -> Result<(), Error> {
    let mut seen = std::collections::HashSet::new();
    match options.iter().find(|option| !seen.insert(&option.key)) {
        Some(repeated) => Err(Error::Usage(format!(
            "{flag} sets '{}' more than once",
            repeated.key
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::ffi::OsString;

    use super::*;
    use crate::cli::tests::run_options;

    fn combine(
        flags: &[&str],
        variables: &[(&str, &str)],
        file: Defaults,
    ) -> Result<Settings, Error> {
        let lookup = |name: &str| {
            variables
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| OsString::from(v))
        };
        Settings::combine(run_options(flags), &Environment(&lookup), file)
    }

    fn file() -> Defaults {
        Defaults {
            ocr: Some("file-ocr".parse().unwrap()),
            audio: Some("file-audio".parse().unwrap()),
            bitrate: NonZeroU32::new(32_000),
            strict: Some(true),
            notice: Some(false),
        }
    }

    #[test]
    fn built_in_defaults_need_no_setup() {
        let settings = combine(&[], &[], Defaults::default()).unwrap();
        assert_eq!(settings.ocr.name, "openrouter-ocr");
        assert_eq!(settings.audio.name, "openrouter-audio");
        assert_eq!(settings.bitrate.get(), 64_000);
        assert!(settings.notice && !settings.strict);
    }

    // @ref LLP 0000.006#precedence
    #[test]
    fn flag_beats_variable_beats_file() {
        let variables = [
            ("READ_IT_OCR_BACKEND", "env-ocr"),
            ("READ_IT_AUDIO_BACKEND", "env-audio"),
        ];
        let settings = combine(&[], &[], file()).unwrap();
        assert_eq!(
            (&*settings.ocr.name, &*settings.audio.name),
            ("file-ocr", "file-audio")
        );
        assert_eq!(settings.bitrate.get(), 32_000);
        assert!(settings.strict && !settings.notice);

        let settings = combine(&[], &variables, file()).unwrap();
        assert_eq!(
            (&*settings.ocr.name, &*settings.audio.name),
            ("env-ocr", "env-audio")
        );

        let flags = [
            "--ocr-backend=flag-ocr",
            "--audio-backend=flag-audio",
            "-b8000",
        ];
        let settings = combine(&flags, &variables, file()).unwrap();
        assert_eq!(
            (&*settings.ocr.name, &*settings.audio.name),
            ("flag-ocr", "flag-audio")
        );
        assert_eq!(settings.bitrate.get(), 8000);
    }

    #[test]
    fn no_strict_turns_off_the_file_setting() {
        assert!(!combine(&["--no-strict"], &[], file()).unwrap().strict);
    }

    // @ref LLP 0000.006#quiet-runs
    #[test]
    fn a_quiet_run_shows_no_notice() {
        let settings = combine(&["--quiet"], &[], Defaults::default()).unwrap();
        assert!(settings.quiet && !settings.notice);
    }

    #[test]
    fn a_bad_variable_is_named() {
        for variable in [
            "READ_IT_OCR_BACKEND",
            "READ_IT_AUDIO_BACKEND",
            "READ_IT_MAX_COST",
        ] {
            let error = combine(&[], &[(variable, "Not Valid")], file()).unwrap_err();
            assert_eq!(error.exit_code(), 2);
            assert!(error.to_string().contains(variable), "{error}");
        }
    }

    #[test]
    fn a_repeated_provider_key_is_an_error() {
        for flag in ["--ocr-option", "--audio-option"] {
            let error = combine(&[flag, "a=1", flag, "a=2"], &[], file()).unwrap_err();
            assert_eq!(error.to_string(), format!("{flag} sets 'a' more than once"));
        }
        let settings = combine(&["--ocr-option=a=1", "--audio-option=a=2"], &[], file()).unwrap();
        assert_eq!(settings.ocr.options.len() + settings.audio.options.len(), 2);
    }
}
