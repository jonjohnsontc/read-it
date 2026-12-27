//! The checks on files that come before anything is sent or paid for.
//!
//! @ref LLP 0000.006#validation

use std::fs;
use std::io::{BufRead, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use crate::context::Context;
use crate::error::Error;
use crate::files::open_regular;
use crate::limits::Limits;
use crate::settings::Settings;
use crate::terminal::escape;

/// A run whose input and outputs have been checked.
#[derive(Debug, PartialEq, Eq)]
pub enum Job {
    /// Convert the PDF to `text`, then narrate that to `audio`.
    Convert {
        pdf: PathBuf,
        text: PathBuf,
        audio: PathBuf,
    },
    /// Narrate markdown the user already has. The file itself is never written.
    ///
    /// @ref LLP 0000.006#narrating-a-markdown-file
    Narrate { markdown: String, audio: PathBuf },
}

/// Checks the input and output files, asking before anything is overwritten.
pub fn check(input: &Path, settings: &Settings, context: &mut Context) -> Result<Job, Error> {
    let folder = context.working_directory.clone();
    let path = folder.join(input);
    let default =
        |extension| PathBuf::from(input.file_name().unwrap_or_default()).with_extension(extension);
    let audio = settings
        .output_audio
        .clone()
        .unwrap_or_else(|| default("mp3"));
    let audio = output_path(&folder, &audio)?;

    if is_markdown(input) {
        reject_ocr_options(settings)?;
        let markdown = read_markdown(&path, &settings.limits)?;
        check_outputs(&path, &[&audio], settings, context)?;
        return Ok(Job::Narrate { markdown, audio });
    }
    check_pdf(&path, &settings.limits)?;
    let text = settings
        .output_text
        .clone()
        .unwrap_or_else(|| default("md"));
    let text = output_path(&folder, &text)?;
    check_outputs(&path, &[&text, &audio], settings, context)?;
    Ok(Job::Convert {
        pdf: path,
        text,
        audio,
    })
}

fn is_markdown(input: &Path) -> bool {
    let extension = input.extension().unwrap_or_default().to_ascii_lowercase();
    extension == "md" || extension == "markdown"
}

fn reject_ocr_options(settings: &Settings) -> Result<(), Error> {
    if settings.output_text.is_some() || !settings.ocr.options.is_empty() {
        return Err(Error::Usage(
            "--output-text and --ocr-option do nothing when the input is markdown".to_string(),
        ));
    }
    Ok(())
}

fn unusable(path: &Path, error: &std::io::Error) -> Error {
    Error::File(format!("cannot use {}: {error}", path.display()))
}

fn too_large(path: &Path, max: u64, flag: &str) -> Error {
    Error::File(format!(
        "{} is over the limit of {max} bytes. {flag} raises the limit",
        path.display()
    ))
}

/// Reads only the start. Whoever sends the PDF must apply the limit again while
/// reading it, because the file can change after this.
fn check_pdf(path: &Path, limits: &Limits) -> Result<(), Error> {
    let max = limits.pdf_mb.bytes();
    let file = open_regular(path).map_err(|error| unusable(path, &error))?;
    let size = file.metadata().map_or(u64::MAX, |metadata| metadata.len());
    if size > max {
        return Err(too_large(path, max, "--max-pdf-size"));
    }
    let mut start = Vec::new();
    // A failed read leaves `start` too short to match.
    let _ = file.take(5).read_to_end(&mut start);
    if start != b"%PDF-" {
        return Err(Error::File(format!(
            "{} is not a PDF. To narrate markdown, give a file that ends in .md",
            path.display()
        )));
    }
    Ok(())
}

/// @ref LLP 0000.007#new-rules — rule 5, the limit is applied while reading
fn read_markdown(path: &Path, limits: &Limits) -> Result<String, Error> {
    let max = limits.text_mb.bytes();
    // One byte over is enough to see that the file is too large.
    let contents = open_regular(path)
        .and_then(|mut file| read_all(&mut file, max.saturating_add(1)))
        .map_err(|error| unusable(path, &error))?;
    if contents.len() as u64 > max {
        return Err(too_large(path, max, "--max-text-size"));
    }
    let text = String::from_utf8(contents).unwrap_or_default();
    if text.trim_start_matches('\u{feff}').trim().is_empty() {
        return Err(Error::File(format!(
            "{} has no readable UTF-8 text",
            path.display()
        )));
    }
    Ok(text)
}

/// Reads up to `max` bytes. A read that fails partway is an error, never a short
/// text, because narrating half a paper would cost money and look complete.
fn read_all(source: &mut dyn Read, max: u64) -> std::io::Result<Vec<u8>> {
    let mut contents = Vec::new();
    source
        .take(max)
        .read_to_end(&mut contents)
        .map(|_| contents)
}

/// @ref LLP 0000.006#output-files
fn check_outputs(
    input: &Path,
    outputs: &[&Path],
    settings: &Settings,
    context: &mut Context,
) -> Result<(), Error> {
    let mut used = vec![comparable(&fs::canonicalize(input).unwrap_or_default())];
    let mut existing = Vec::new();
    for output in outputs {
        let resolved = comparable(&resolve(output)?);
        if used.contains(&resolved) {
            return Err(Error::File(format!(
                "{} is already used by this run. The input and each output must be different files",
                output.display()
            )));
        }
        used.push(resolved);
        if exists(output)? {
            existing.push(output.display().to_string());
        }
    }
    if existing.is_empty() || settings.force {
        return Ok(());
    }
    let names = existing.join(" and ");
    if settings.quiet || !context.can_ask {
        return Err(Error::File(format!(
            "this would overwrite {names}. --force allows it"
        )));
    }
    if ask_to_overwrite(&names, context.stdin, context.stderr) {
        Ok(())
    } else {
        Err(Error::Declined)
    }
}

/// The output's path without a trailing `/` or `/.`, which would name a folder
/// and hide the file that is there.
fn output_path(folder: &Path, name: &Path) -> Result<PathBuf, Error> {
    let path = folder.join(name);
    match path.file_name() {
        Some(name) => Ok(path.with_file_name(name)),
        None => Err(Error::File(format!(
            "{} is not a file name",
            path.display()
        ))),
    }
}

/// The path with its links followed, so that two names for one file compare equal.
fn resolve(output: &Path) -> Result<PathBuf, Error> {
    let folder = output.with_file_name("");
    match fs::canonicalize(&folder) {
        Ok(folder) => {
            Ok(fs::canonicalize(output)
                .unwrap_or(folder.join(output.file_name().unwrap_or_default())))
        }
        Err(error) => Err(Error::File(format!(
            "cannot write to {}: {error}",
            folder.display()
        ))),
    }
}

/// Ignores case, because macOS and Windows normally do.
fn comparable(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Whether the output would replace a file. A link that leads nowhere counts.
fn exists(output: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(output) {
        Ok(_) if fs::metadata(output).is_ok_and(|metadata| !metadata.is_file()) => Err(
            Error::File(format!("{} is not a regular file", output.display())),
        ),
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(Error::File(format!(
            "cannot write to {}: {error}",
            output.display()
        ))),
    }
}

/// Anything but a clear yes, including no answer, means no.
///
/// @ref LLP 0000.007#new-rules — rule 1, the names are escaped
fn ask_to_overwrite(names: &str, stdin: &mut dyn BufRead, stderr: &mut dyn Write) -> bool {
    let _ = write!(stderr, "Overwrite {}? [y/N] ", escape(names));
    let _ = stderr.flush();
    let mut answer = String::new();
    let _ = stdin.take(100).read_line(&mut answer);
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::cli::tests::run_options;
    use crate::config::Defaults;
    use crate::context::Environment;

    struct Folder(TempDir);

    impl Folder {
        fn new() -> Self {
            let folder = Folder(tempfile::tempdir().unwrap());
            folder.write("paper.pdf", b"%PDF-1.7\n");
            folder.write("notes.md", b"# Notes\n");
            folder
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.path().join(name)
        }

        fn write(&self, name: &str, contents: &[u8]) {
            fs::write(self.path(name), contents).unwrap();
        }

        /// Runs the checks as if at a terminal, and returns the question asked too.
        fn check_answering(
            &self,
            input: &str,
            flags: &[&str],
            answer: &str,
        ) -> (Result<Job, Error>, String) {
            self.check_with(input, flags, answer, true)
        }

        fn check(&self, input: &str, flags: &[&str]) -> Result<Job, Error> {
            let (result, asked) = self.check_with(input, flags, "yes\n", false);
            assert_eq!(asked, "");
            result
        }

        fn check_with(
            &self,
            input: &str,
            flags: &[&str],
            answer: &str,
            can_ask: bool,
        ) -> (Result<Job, Error>, String) {
            let settings = Settings::combine(
                run_options(flags),
                &Environment(&|_| None),
                Defaults::default(),
            )
            .unwrap();
            let (mut stdin, mut stdout, mut stderr) = (answer.as_bytes(), Vec::new(), Vec::new());
            let mut context = Context {
                environment: Environment(&|_| None),
                working_directory: self.0.path().to_path_buf(),
                stdin: &mut stdin,
                stdout: &mut stdout,
                stderr: &mut stderr,
                can_ask,
            };
            let result = check(Path::new(input), &settings, &mut context);
            assert!(stdout.is_empty());
            (result, String::from_utf8(stderr).unwrap())
        }

        fn problem(&self, input: &str, flags: &[&str]) -> String {
            self.check(input, flags).unwrap_err().to_string()
        }
    }

    #[test]
    fn outputs_are_named_after_the_input_in_the_working_directory() {
        let folder = Folder::new();
        fs::create_dir(folder.path("papers")).unwrap();
        folder.write("papers/a.v2.pdf", b"%PDF-");
        assert_eq!(
            folder.check("papers/a.v2.pdf", &[]),
            Ok(Job::Convert {
                pdf: folder.path("papers/a.v2.pdf"),
                text: folder.path("a.v2.md"),
                audio: folder.path("a.v2.mp3"),
            })
        );
    }

    #[test]
    fn output_names_are_used_as_given() {
        let folder = Folder::new();
        assert_eq!(
            folder.check("paper.pdf", &["--output-text=t.txt", "--output-audio=a"]),
            Ok(Job::Convert {
                pdf: folder.path("paper.pdf"),
                text: folder.path("t.txt"),
                audio: folder.path("a"),
            })
        );
    }

    // @ref LLP 0000.006#narrating-a-markdown-file
    #[test]
    fn markdown_is_narrated_without_writing_text() {
        let folder = Folder::new();
        folder.write("B.MarkDown", b"# B");
        assert_eq!(
            folder.check("notes.md", &[]),
            Ok(Job::Narrate {
                markdown: "# Notes\n".into(),
                audio: folder.path("notes.mp3")
            })
        );
        assert!(matches!(
            folder.check("B.MarkDown", &[]),
            Ok(Job::Narrate { .. })
        ));
    }

    #[test]
    fn ocr_flags_are_refused_for_markdown() {
        let folder = Folder::new();
        for flag in ["--output-text=x.md", "--ocr-option=a=1"] {
            assert_eq!(
                folder.check("notes.md", &[flag]).unwrap_err().exit_code(),
                2
            );
        }
    }

    #[test]
    fn a_read_that_fails_partway_is_an_error() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("disk error"))
            }
        }
        assert!(read_all(&mut b"# Start".chain(Broken), 100).is_err());
        assert_eq!(read_all(&mut &b"# Start"[..], 3).unwrap(), b"# S");
    }

    #[test]
    fn markdown_must_hold_text() {
        let folder = Folder::new();
        folder.write("blank.md", b" \n");
        folder.write("binary.md", &[0xff, 0xfe]);
        folder.write("mark.md", b"\xef\xbb\xbf\n");
        assert!(
            folder
                .problem("mark.md", &[])
                .contains("no readable UTF-8 text")
        );
        assert!(
            folder
                .problem("blank.md", &[])
                .contains("no readable UTF-8 text")
        );
        assert!(
            folder
                .problem("binary.md", &[])
                .contains("no readable UTF-8 text")
        );
        assert!(folder.problem("missing.md", &[]).contains("cannot use"));
    }

    // @ref LLP 0000.006#validation — the PDF exists, is a regular file, and begins as one
    #[test]
    fn the_pdf_must_be_one() {
        let folder = Folder::new();
        folder.write("fake.pdf", b"<html>");
        folder.write("empty.pdf", b"");
        fs::create_dir(folder.path("folder.pdf")).unwrap();
        assert!(folder.problem("fake.pdf", &[]).contains("is not a PDF"));
        assert!(folder.problem("empty.pdf", &[]).contains("is not a PDF"));
        assert!(
            folder
                .problem("folder.pdf", &[])
                .contains("not a regular file")
        );
        assert!(folder.problem("missing.pdf", &[]).contains("cannot use"));
    }

    // @ref LLP 0000.007#size-limits
    #[test]
    fn an_input_is_accepted_up_to_its_limit() {
        let folder = Folder::new();
        folder.write("ten.pdf", b"%PDF-67890");
        folder.write("text.md", b"1234567890");
        for (input, flag) in [
            ("ten.pdf", "--max-pdf-size"),
            ("text.md", "--max-text-size"),
        ] {
            assert!(folder.check(input, &[&format!("{flag}=0.000011")]).is_ok());
            assert!(folder.check(input, &[&format!("{flag}=0.00001")]).is_ok());
            let problem = folder.problem(input, &[&format!("{flag}=0.000009")]);
            assert!(
                problem.contains(&format!("over the limit of 9 bytes. {flag}")),
                "{problem}"
            );
        }
    }

    // @ref LLP 0000.006#quiet-runs
    #[test]
    fn without_a_way_to_ask_an_existing_file_stops_the_run() {
        let folder = Folder::new();
        folder.write("paper.md", b"old");
        folder.write("paper.mp3", b"old");
        assert!(folder.problem("paper.pdf", &[]).contains("--force"));
        let (result, asked) = folder.check_answering("paper.pdf", &["--quiet"], "yes\n");
        assert!(result.unwrap_err().to_string().contains("--force"));
        assert_eq!(asked, "");
        assert!(folder.check("paper.pdf", &["--force"]).is_ok());
    }

    #[test]
    fn overwriting_needs_a_yes() {
        let folder = Folder::new();
        folder.write("paper.md", b"old");
        for yes in ["y\n", "YES\r\n", "yes"] {
            let (result, asked) = folder.check_answering("paper.pdf", &[], yes);
            assert!(result.is_ok(), "{yes:?}");
            assert!(
                asked.starts_with("Overwrite ") && asked.ends_with("paper.md? [y/N] "),
                "{asked}"
            );
        }
        for no in ["", "\n", "n\n", "yep\n", &"y".repeat(1000)] {
            assert_eq!(
                folder.check_answering("paper.pdf", &[], no).0,
                Err(Error::Declined)
            );
        }
        assert_eq!(fs::read(folder.path("paper.md")).unwrap(), b"old");
    }

    // @ref LLP 0000.006#output-files — not even --force replaces the input
    #[test]
    fn files_of_one_run_must_differ() {
        let folder = Folder::new();
        for flags in [
            ["--force", "--output-text=paper.pdf"],
            ["--force", "--output-audio=./paper.pdf"],
            ["--output-text=same", "--output-audio=./same"],
            ["--output-text=Talk", "--output-audio=talk"],
        ] {
            assert!(
                folder.problem("paper.pdf", &flags).contains("already used"),
                "{flags:?}"
            );
        }
        assert!(
            folder
                .problem("notes.md", &["-f", "--output-audio=notes.md"])
                .contains("already used")
        );
    }

    #[test]
    fn an_output_must_be_a_file_in_an_existing_folder() {
        let folder = Folder::new();
        fs::create_dir(folder.path("folder")).unwrap();
        let problem = |flag| folder.problem("paper.pdf", &["--force", flag]);
        assert!(problem("--output-text=missing/a.md").contains("cannot write to"));
        assert!(problem("--output-text=paper.pdf/a.md").contains("cannot write to"));
        assert!(problem("--output-audio=folder").contains("not a regular file"));
        assert!(problem("--output-audio=folder/..").contains("not a file name"));
        assert!(problem("--output-text=folder/..").contains("not a file name"));
    }

    // @ref LLP 0000.006#output-files — an existing output is found however it is written
    #[test]
    fn a_trailing_slash_does_not_hide_an_existing_file() {
        let folder = Folder::new();
        folder.write("old.md", b"old");
        for name in ["old.md/", "old.md/."] {
            let flag = format!("--output-text={name}");
            assert!(
                folder
                    .problem("paper.pdf", &[&flag])
                    .contains("would overwrite"),
                "{name}"
            );
            match folder.check("paper.pdf", &["--force", &flag]).unwrap() {
                Job::Convert { text, .. } => {
                    assert_eq!(text.as_os_str(), folder.path("old.md").as_os_str());
                }
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn an_output_that_cannot_be_checked_is_an_error() {
        let flag = format!("--output-text={}", "x".repeat(300));
        assert!(
            Folder::new()
                .problem("paper.pdf", &[&flag])
                .contains("cannot write to")
        );
    }

    // Stands in for a pipe, which would hang a test that reached it.
    #[cfg(unix)]
    #[test]
    fn devices_are_refused() {
        let folder = Folder::new();
        for (input, flags) in [
            ("/dev/null", &[][..]),
            ("paper.pdf", &["--force", "--output-audio=/dev/null"]),
        ] {
            assert!(
                folder.problem(input, flags).contains("not a regular file"),
                "{input}"
            );
        }
    }

    // @ref LLP 0000.007#new-rules — rule 1: a file name cannot forge the question
    #[cfg(unix)]
    #[test]
    fn names_in_the_question_are_escaped() {
        let folder = Folder::new();
        folder.write("\u{1b}[2J\n.md", b"old");
        let flag = "--output-text=\u{1b}[2J\n.md";
        let (_, asked) = folder.check_answering("paper.pdf", &[flag], "");
        assert!(asked.ends_with("\\u{1b}[2J\\n.md? [y/N] "), "{asked}");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_followed_when_comparing_and_checking() {
        use std::os::unix::fs::symlink;
        let folder = Folder::new();
        symlink(folder.path("paper.pdf"), folder.path("link.mp3")).unwrap();
        symlink(folder.path("nowhere"), folder.path("dangling.mp3")).unwrap();
        assert!(
            folder
                .problem("paper.pdf", &["-f", "--output-audio=link.mp3"])
                .contains("already used")
        );
        assert!(
            folder
                .problem("paper.pdf", &["--output-audio=dangling.mp3"])
                .contains("would overwrite")
        );
    }
}
