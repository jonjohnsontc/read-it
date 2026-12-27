//! The command line: what can be typed, and nothing about what it does.
//!
//! @ref LLP 0000.006#flags — names and meanings of the flags

use std::ffi::OsString;
use std::fmt;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::str::FromStr;

use clap::builder::NonEmptyStringValueParser;
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use serde::Deserialize;

use crate::terminal::{escape, escape_lines};

/// Turn a PDF paper into markdown and a narrated MP3.
///
/// A markdown file is narrated as it is, without the OCR step.
// @ref LLP 0000.006#commands — a file named like a subcommand is given as ./add
#[derive(Debug, Parser)]
#[command(
    name = "read-it",
    version,
    override_usage = "read-it [OPTIONS] <PDF|MARKDOWN>\n       read-it <COMMAND>",
    args_conflicts_with_subcommands = true,
    args_override_self = true,
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// The PDF to convert and narrate, or a markdown file to narrate
    #[arg(value_name = "PDF|MARKDOWN")]
    inputs: Vec<PathBuf>,

    #[command(flatten)]
    options: RunOptions,
}

/// What the user asked for.
#[derive(Debug)]
pub enum Invocation {
    Run {
        input: PathBuf,
        options: Box<RunOptions>,
    },
    Command(Command),
}

#[derive(Debug, Default, Args)]
pub struct RunOptions {
    /// Overwrite existing output files without asking
    #[arg(long, short)]
    pub force: bool,

    /// Name of the audio file [default: the input's name, with .mp3]
    #[arg(long, value_name = "NAME")]
    pub output_audio: Option<PathBuf>,

    /// Name of the markdown file [default: the input's name, with .md]
    #[arg(long, value_name = "NAME")]
    pub output_text: Option<PathBuf>,

    /// Bitrate of the audio file
    #[arg(
        long,
        short,
        value_name = "BITS-PER-SECOND",
        allow_negative_numbers = true
    )]
    pub bitrate: Option<NonZeroU32>,

    /// Voice, named as the provider names it
    #[arg(long, value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub voice: Option<String>,

    /// How the narration should sound
    #[arg(long, value_name = "TEXT", value_parser = NonEmptyStringValueParser::new())]
    pub style: Option<String>,

    /// Backend that converts the PDF
    #[arg(long, value_name = "NAME")]
    pub ocr_backend: Option<BackendName>,

    /// Backend that narrates the text
    #[arg(long, value_name = "NAME")]
    pub audio_backend: Option<BackendName>,

    /// Extra argument for the OCR provider. Can be repeated
    #[arg(long = "ocr-option", value_name = "KEY=VALUE")]
    pub ocr_options: Vec<ProviderOption>,

    /// Extra argument for the narration provider. Can be repeated
    #[arg(long = "audio-option", value_name = "KEY=VALUE")]
    pub audio_options: Vec<ProviderOption>,

    /// Fail if an option can't be honored exactly, or current prices can't be fetched
    #[arg(long, overrides_with = "no_strict")]
    pub strict: bool,

    /// Turn off `strict` from the configuration file for this run
    #[arg(long, overrides_with = "strict")]
    pub no_strict: bool,

    /// Most a run may cost, by estimate [env: READ_IT_MAX_COST] [default: 5]
    #[arg(long, value_name = "USD", allow_negative_numbers = true)]
    pub max_cost: Option<String>,

    /// Largest PDF to accept [env: READ_IT_MAX_PDF_SIZE] [default: 50]
    #[arg(long, value_name = "MB", allow_negative_numbers = true)]
    pub max_pdf_size: Option<String>,

    /// Most text to accept [env: READ_IT_MAX_TEXT_SIZE] [default: 5]
    #[arg(long, value_name = "MB", allow_negative_numbers = true)]
    pub max_text_size: Option<String>,

    /// Most audio to accept from the provider [env: READ_IT_MAX_AUDIO_SIZE]
    /// [default: twice the estimate]
    #[arg(long, value_name = "MB", allow_negative_numbers = true)]
    pub max_audio_size: Option<String>,

    /// Print nothing except errors
    #[arg(long, short, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Show details of each request, without credentials or document content
    #[arg(long)]
    pub verbose: bool,
}

impl RunOptions {
    /// What the flags say about `strict`, if anything.
    pub fn strict(&self) -> Option<bool> {
        (self.strict || self.no_strict).then_some(self.strict)
    }
}

// @ref LLP 0000.005#primitives — what each command does
#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Choose the default backends
    Setup,
    /// Register a backend
    Add(AddArgs),
    /// Show the registered backends
    List,
    /// Remove a backend
    Remove { name: BackendName },
    /// Fetch voices, prices and options again
    Refresh {
        /// Refresh this provider only
        #[arg(value_parser = NonEmptyStringValueParser::new())]
        provider: Option<String>,
    },
}

/// @ref LLP 0000.006#arguments-of-add
#[derive(Debug, PartialEq, Eq, Args)]
pub struct AddArgs {
    /// Name for the backend: lowercase letters, digits and hyphens
    pub name: BackendName,

    /// What the backend does
    #[arg(long)]
    pub kind: Kind,

    /// Provider that runs the model, such as openrouter
    #[arg(long, value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub provider: String,

    /// The provider's own name for the model
    #[arg(long, value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub model: String,

    /// Environment variable that holds the key, never the key itself
    #[arg(long, value_name = "VARIABLE", value_parser = NonEmptyStringValueParser::new())]
    pub credential: Option<String>,

    /// Default voice, for an audio backend
    #[arg(long, value_name = "NAME", value_parser = NonEmptyStringValueParser::new())]
    pub voice: Option<String>,

    /// Default style, for an audio backend
    #[arg(long, value_name = "TEXT", value_parser = NonEmptyStringValueParser::new())]
    pub style: Option<String>,

    /// Default extra argument for the provider. Can be repeated
    #[arg(long = "option", value_name = "KEY=VALUE")]
    pub options: Vec<ProviderOption>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Kind {
    Ocr,
    Audio,
}

/// A backend's name, known to be well formed but not to exist.
///
/// @ref LLP 0000.005#backend-specification — lowercase letters, digits and hyphens
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct BackendName(String);

impl FromStr for BackendName {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if !name.is_empty() && name.chars().all(allowed) {
            Ok(BackendName(name.to_string()))
        } else {
            Err("a backend name is made of lowercase letters, digits and hyphens".to_string())
        }
    }
}

impl TryFrom<String> for BackendName {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        name.parse()
    }
}

impl fmt::Display for BackendName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One `KEY=VALUE` for a provider, passed on without being interpreted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderOption {
    pub key: String,
    pub value: String,
}

impl FromStr for ProviderOption {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        match text.split_once('=') {
            Some((key, value)) if !key.is_empty() => Ok(ProviderOption {
                key: key.to_string(),
                value: value.to_string(),
            }),
            _ => Err("expected KEY=VALUE".to_string()),
        }
    }
}

/// Text to print instead of running: help, the version, or a usage error.
#[derive(Debug)]
pub struct Message {
    pub text: String,
    pub is_error: bool,
}

/// Reads the command line. `args` starts with the program's name.
pub fn parse(args: &[OsString]) -> Result<Invocation, Message> {
    match parse_with_clap(args) {
        Ok(invocation) => Ok(invocation),
        Err(error) => {
            // clap repeats arguments in its messages. Parsing them again already
            // escaped gives the same message with nothing in it to forge a line.
            // @ref LLP 0000.007#new-rules — rule 1, terminal output
            let escaped = args.iter().map(|arg| escape(&arg.to_string_lossy()).into());
            let error = parse_with_clap(&escaped.collect::<Vec<_>>())
                .err()
                .unwrap_or(error);
            Err(Message {
                text: escape_lines(&error.render().to_string()),
                is_error: error.use_stderr(),
            })
        }
    }
}

fn parse_with_clap(args: &[OsString]) -> Result<Invocation, clap::Error> {
    let mut command = Cli::command();
    let mut cli = command
        .try_get_matches_from_mut(args)
        .and_then(|matches| Cli::from_arg_matches(&matches))?;
    if let Some(command) = cli.command {
        return Ok(Invocation::Command(command));
    }
    match (cli.inputs.pop(), cli.inputs.is_empty()) {
        // @ref LLP 0000.006#commands
        (Some(input), true) if command.find_subcommand(&input).is_some() => {
            let name = input.display();
            Err(command.error(
                ErrorKind::ArgumentConflict,
                format!(
                    "{name} is a command and takes no flags of a run. For a file, give ./{name}"
                ),
            ))
        }
        (Some(input), true) => Ok(Invocation::Run {
            input,
            options: Box::new(cli.options),
        }),
        (Some(_), false) => Err(command.error(
            ErrorKind::TooManyValues,
            "give one file at a time. A name with spaces in it needs quotes",
        )),
        (None, _) => Err(command.error(
            ErrorKind::MissingRequiredArgument,
            "give the PDF to convert, or a markdown file to narrate",
        )),
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
pub(crate) mod tests {
    use super::*;

    fn parse_all(args: &[&str]) -> Result<Invocation, Message> {
        let args: Vec<OsString> = std::iter::once("read-it")
            .chain(args.iter().copied())
            .map(Into::into)
            .collect();
        parse(&args)
    }

    pub(crate) fn run_options(args: &[&str]) -> RunOptions {
        let args: Vec<&str> = args.iter().copied().chain(["paper.pdf"]).collect();
        match parse_all(&args).expect("a valid command line") {
            Invocation::Run { options, .. } => *options,
            Invocation::Command(command) => panic!("not a run: {command:?}"),
        }
    }

    fn command(args: &[&str]) -> Command {
        match parse_all(args).expect("a valid command line") {
            Invocation::Command(command) => command,
            Invocation::Run { input, .. } => panic!("not a command: {input:?}"),
        }
    }

    fn usage_error(args: &[&str]) -> String {
        let message = parse_all(args).expect_err("an invalid command line");
        assert!(message.is_error);
        message.text
    }

    #[test]
    fn definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn every_run_flag_is_read() {
        let options = run_options(&[
            "-f",
            "--output-audio=a.mp3",
            "--output-text=t.md",
            "-b",
            "96000",
            "--voice=Kore",
            "--style=calm",
            "--ocr-backend=my-ocr2",
            "--audio-backend=my-audio",
            "--ocr-option=a=1",
            "--ocr-option=b=x=y",
            "--audio-option=c=",
            "--max-cost=1",
            "--max-pdf-size=2",
            "--max-text-size=3",
            "--max-audio-size=4",
            "--verbose",
        ]);
        assert!(options.force && options.verbose && !options.quiet);
        assert_eq!(options.output_audio, Some("a.mp3".into()));
        assert_eq!(options.output_text, Some("t.md".into()));
        assert_eq!(options.bitrate.map(NonZeroU32::get), Some(96000));
        assert_eq!(options.voice.as_deref(), Some("Kore"));
        assert_eq!(options.style.as_deref(), Some("calm"));
        assert_eq!(
            options.ocr_backend.map(|n| n.to_string()).as_deref(),
            Some("my-ocr2")
        );
        assert_eq!(
            options.audio_backend.map(|n| n.to_string()).as_deref(),
            Some("my-audio")
        );
        let pairs: Vec<_> = options
            .ocr_options
            .iter()
            .map(|o| (o.key.as_str(), o.value.as_str()))
            .collect();
        assert_eq!(pairs, [("a", "1"), ("b", "x=y")]);
        assert_eq!(options.audio_options[0].value, "");
        assert_eq!(options.max_cost.as_deref(), Some("1"));
        assert_eq!(options.max_pdf_size.as_deref(), Some("2"));
        assert_eq!(options.max_text_size.as_deref(), Some("3"));
        assert_eq!(options.max_audio_size.as_deref(), Some("4"));
    }

    #[test]
    fn the_last_strict_flag_wins() {
        assert_eq!(run_options(&["--strict", "--strict"]).strict(), Some(true));
        assert_eq!(run_options(&[]).strict(), None);
        assert_eq!(run_options(&["--strict"]).strict(), Some(true));
        assert_eq!(
            run_options(&["--strict", "--no-strict"]).strict(),
            Some(false)
        );
        assert_eq!(
            run_options(&["--no-strict", "--strict"]).strict(),
            Some(true)
        );
    }

    #[test]
    fn subcommands_are_read() {
        assert_eq!(command(&["setup"]), Command::Setup);
        assert_eq!(command(&["list"]), Command::List);
        assert_eq!(
            command(&["remove", "x"]),
            Command::Remove {
                name: "x".parse().unwrap()
            }
        );
        assert_eq!(command(&["refresh"]), Command::Refresh { provider: None });
        assert_eq!(
            command(&["refresh", "openrouter"]),
            Command::Refresh {
                provider: Some("openrouter".into())
            }
        );
        assert_eq!(
            command(&[
                "add",
                "x",
                "--kind=audio",
                "--provider=p",
                "--model=m",
                "--option=k=v"
            ]),
            Command::Add(AddArgs {
                name: "x".parse().unwrap(),
                kind: Kind::Audio,
                provider: "p".into(),
                model: "m".into(),
                credential: None,
                voice: None,
                style: None,
                options: vec!["k=v".parse().unwrap()],
            })
        );
    }

    // @ref LLP 0000.006#commands
    #[test]
    fn a_file_named_like_a_subcommand_needs_a_path() {
        match parse_all(&["./add"]).unwrap() {
            Invocation::Run { input, .. } => assert_eq!(input, PathBuf::from("./add")),
            other => panic!("{other:?}"),
        }
    }

    // @ref LLP 0000.006#validation
    #[test]
    fn bad_values_are_usage_errors() {
        for bad in [
            &["--bitrate=0", "a.pdf"][..],
            &["--bitrate", "-1", "a.pdf"],
            &["--bitrate=64k", "a.pdf"],
            &["--voice=", "a.pdf"],
            &["--ocr-backend=My_OCR", "a.pdf"],
            &["--audio-backend=", "a.pdf"],
            &["--ocr-option=novalue", "a.pdf"],
            &["--audio-option==v", "a.pdf"],
            &["--quiet", "--verbose", "a.pdf"],
            &["list", "--force"],
            &["--force", "list"],
            &["add", "x"],
            &["a.pdf", "b.pdf"],
            &["--nope", "a.pdf"],
        ] {
            assert!(usage_error(bad).starts_with("error: "), "{bad:?}");
        }
    }

    #[test]
    fn a_missing_input_says_what_to_give() {
        assert!(usage_error(&[]).contains("give the PDF to convert"));
    }

    #[test]
    fn an_unquoted_name_with_spaces_is_explained() {
        assert!(usage_error(&["My", "Paper.pdf"]).contains("needs quotes"));
    }

    #[test]
    fn help_and_version_are_not_errors() {
        let help = parse_all(&["--help"]).unwrap_err();
        assert!(!help.is_error && help.text.contains("--max-cost <USD>"));
        let version = parse_all(&["--version"]).unwrap_err();
        assert_eq!(
            version.text,
            format!("read-it {}\n", env!("CARGO_PKG_VERSION"))
        );
    }

    // @ref LLP 0000.007#new-rules — rule 1: an argument cannot forge output
    #[test]
    fn arguments_in_messages_are_escaped() {
        let text = usage_error(&["--voice", "a", "--\u{1b}[2J\nerror: forged"]);
        assert!(text.contains("\\u{1b}[2J\\nerror: forged"), "{text}");
        assert!(
            !text.contains('\u{1b}') && !text.contains("\nerror: forged"),
            "{text}"
        );
    }
}
