//! Opening files that come from outside.

use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

/// Opens a regular file. Anything else is refused before it is opened, because
/// opening a pipe can wait forever.
pub fn open_regular(path: &Path) -> Result<File> {
    fs::metadata(path).and_then(|metadata| {
        if metadata.is_file() {
            File::open(path)
        } else {
            Err(Error::new(
                ErrorKind::InvalidInput,
                "it is not a regular file",
            ))
        }
    })
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn only_a_regular_file_is_opened() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file");
        assert_eq!(open_regular(&path).unwrap_err().kind(), ErrorKind::NotFound);
        fs::write(&path, "x").unwrap();
        assert!(open_regular(&path).is_ok());
        assert_eq!(
            open_regular(folder.path()).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }

    // Stands in for a pipe, which would hang a test that reached it.
    #[cfg(unix)]
    #[test]
    fn a_device_is_refused() {
        assert_eq!(
            open_regular(Path::new("/dev/null")).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }
}
