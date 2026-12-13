//! Open a file or directory with the desktop's default application.
//!
//! The path is passed as a single argv entry to the configured program
//! (default `xdg-open`); no shell is involved, so file names cannot inject
//! commands. The child is detached into its own process group so it
//! neither blocks Flux nor receives its Ctrl+C.

use std::{
    io,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    thread,
};

pub fn open(opener: &str, path: &Path) -> io::Result<()> {
    if opener.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "no opener configured",
        ));
    }
    let mut child = Command::new(opener)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    // Reap the child when it exits so it never lingers as a zombie.
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
