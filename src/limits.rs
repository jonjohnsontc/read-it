//! The limits on what a run may cost and how much it may read.
//!
//! @ref LLP 0000.007#limits — the defaults, and why each limit exists

use crate::cli::RunOptions;
use crate::context::Environment;
use crate::error::Error;

/// A limit, and where it came from.
///
/// The source is kept because the disclosure notice names it when a limit is
/// above its default.
/// @ref LLP 0000.007#overrides
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limit {
    pub value: f64,
    pub source: Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Default,
    Flag(&'static str),
    Variable(&'static str),
}

impl Limit {
    /// A limit in megabytes, as a whole number of bytes. One MB is 1,000,000 bytes.
    pub fn bytes(&self) -> u64 {
        (self.value * 1_000_000.0).round() as u64
    }

    fn default(value: f64) -> Self {
        Limit {
            value,
            source: Source::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub cost_usd: Limit,
    pub pdf_mb: Limit,
    pub text_mb: Limit,
    /// Without one, the limit is twice the estimated length of the audio.
    pub audio_mb: Option<Limit>,
}

impl Limits {
    pub fn read(options: &RunOptions, environment: &Environment) -> Result<Self, Error> {
        let limit = |flag: &Option<String>, flag_name, variable| {
            read_one(flag.as_deref(), flag_name, variable, environment)
        };
        Ok(Limits {
            cost_usd: limit(&options.max_cost, "--max-cost", "READ_IT_MAX_COST")?
                .unwrap_or(Limit::default(5.0)),
            pdf_mb: limit(
                &options.max_pdf_size,
                "--max-pdf-size",
                "READ_IT_MAX_PDF_SIZE",
            )?
            .unwrap_or(Limit::default(50.0)),
            text_mb: limit(
                &options.max_text_size,
                "--max-text-size",
                "READ_IT_MAX_TEXT_SIZE",
            )?
            .unwrap_or(Limit::default(5.0)),
            audio_mb: limit(
                &options.max_audio_size,
                "--max-audio-size",
                "READ_IT_MAX_AUDIO_SIZE",
            )?,
        })
    }
}

/// @ref LLP 0000.006#precedence — a flag beats a variable
fn read_one(
    flag: Option<&str>,
    flag_name: &'static str,
    variable: &'static str,
    environment: &Environment,
) -> Result<Option<Limit>, Error> {
    if let Some(text) = flag {
        return parse(text, flag_name, Source::Flag(flag_name)).map(Some);
    }
    match environment.get(variable) {
        Some(text) => parse(
            &text.to_string_lossy(),
            variable,
            Source::Variable(variable),
        )
        .map(Some),
        None => Ok(None),
    }
}

/// @ref LLP 0000.007#overrides — a positive, finite number, so no limit can be switched off
fn parse(text: &str, name: &str, source: Source) -> Result<Limit, Error> {
    match text.parse::<f64>() {
        Ok(value) if value.is_finite() && value > 0.0 => Ok(Limit { value, source }),
        _ => Err(Error::Usage(format!(
            "{name} must be a number above 0, not '{text}'"
        ))),
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use std::ffi::OsString;

    use super::*;
    use crate::cli::tests::run_options;

    fn read(flags: &[&str], variables: &[(&str, &str)]) -> Result<Limits, Error> {
        let lookup = |name: &str| {
            variables
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| OsString::from(v))
        };
        Limits::read(&run_options(flags), &Environment(&lookup))
    }

    #[test]
    fn defaults_apply_when_nothing_is_set() {
        let limits = read(&[], &[]).unwrap();
        assert_eq!(limits.cost_usd, Limit::default(5.0));
        assert_eq!(limits.pdf_mb.bytes(), 50_000_000);
        assert_eq!(limits.text_mb.bytes(), 5_000_000);
        assert_eq!(limits.audio_mb, None);
    }

    // @ref LLP 0000.006#precedence
    #[test]
    fn a_flag_beats_a_variable_and_a_variable_beats_the_default() {
        let names = [
            ("--max-cost", "READ_IT_MAX_COST"),
            ("--max-pdf-size", "READ_IT_MAX_PDF_SIZE"),
            ("--max-text-size", "READ_IT_MAX_TEXT_SIZE"),
            ("--max-audio-size", "READ_IT_MAX_AUDIO_SIZE"),
        ];
        let pick = |limits: Limits, index: usize| {
            [
                Some(limits.cost_usd),
                Some(limits.pdf_mb),
                Some(limits.text_mb),
                limits.audio_mb,
            ][index]
                .unwrap()
        };
        for (index, (flag, variable)) in names.into_iter().enumerate() {
            let from_variable = pick(read(&[], &[(variable, "7.5")]).unwrap(), index);
            assert_eq!(
                from_variable,
                Limit {
                    value: 7.5,
                    source: Source::Variable(variable)
                }
            );
            let from_flag = pick(read(&[flag, "8"], &[(variable, "7.5")]).unwrap(), index);
            assert_eq!(
                from_flag,
                Limit {
                    value: 8.0,
                    source: Source::Flag(flag)
                }
            );
        }
    }

    // @ref LLP 0000.007#overrides — there is no "unlimited" value
    #[test]
    fn a_limit_cannot_be_switched_off() {
        for bad in [
            "0", "-1", "NaN", "inf", "infinity", "1e999", "none", "5 USD",
        ] {
            let flag = format!("--max-cost={bad}");
            assert!(matches!(read(&[&flag], &[]), Err(Error::Usage(_))), "{bad}");
            for variable in [
                "READ_IT_MAX_COST",
                "READ_IT_MAX_PDF_SIZE",
                "READ_IT_MAX_TEXT_SIZE",
                "READ_IT_MAX_AUDIO_SIZE",
            ] {
                let error = read(&[], &[(variable, bad)]).unwrap_err();
                assert!(error.to_string().contains(variable), "{error}");
            }
        }
    }
}
