use std::io::{self, Write};
use std::process::{Command, Stdio};

pub(crate) fn copy(text: &str) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("/usr/bin/pbcopy");
    #[cfg(target_os = "linux")]
    let mut command =
        linux_command(std::env::var_os("WAYLAND_DISPLAY").is_some_and(|value| !value.is_empty()));

    copy_with(&mut command, text)
}

#[cfg(any(target_os = "linux", test))]
fn linux_command(wayland: bool) -> Command {
    if wayland {
        let mut command = Command::new("wl-copy");
        command.args(["--type", "text/plain;charset=utf-8"]);

        command
    } else {
        let mut command = Command::new("xclip");
        command.args(["-selection", "clipboard", "-in"]);

        command
    }
}

fn copy_with(command: &mut Command, text: &str) -> io::Result<()> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let written = child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(text.as_bytes());
    let status = child.wait()?;

    written?;

    if !status.success() {
        return Err(io::Error::other("clipboard is unavailable"));
    }

    Ok(())
}

#[cfg(test)]
#[path = "clipboard.test.rs"]
mod tests;
