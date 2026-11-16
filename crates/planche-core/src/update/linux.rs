use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::{Error, Result};

use super::UpdateKind;

pub(super) fn kind() -> UpdateKind {
    if std::env::var_os("APPIMAGE").is_some_and(|path| !path.is_empty()) {
        UpdateKind::Appimage
    } else {
        UpdateKind::Deb
    }
}

pub(super) fn install(_bytes: &[u8], _version: &str) -> Result<()> {
    Err(Error::Update(
        "Close Planche and install the verified download manually".into(),
    ))
}

pub(super) fn save(bytes: &[u8], version: &str, kind: UpdateKind) -> Result<String> {
    let directory = crate::platform::data_dir().map_err(io)?.join("updates");

    save_at(bytes, version, kind, &directory)
}

fn save_at(bytes: &[u8], version: &str, kind: UpdateKind, directory: &Path) -> Result<String> {
    semver::Version::parse(version).map_err(|error| Error::Update(error.to_string()))?;
    let filename = match kind {
        UpdateKind::Deb => format!("Planche_{version}_amd64.deb"),
        UpdateKind::Appimage => format!("Planche_{version}_x86_64.AppImage"),
        UpdateKind::Automatic => return Err(Error::Update("unsupported Linux package".into())),
    };

    fs::create_dir_all(directory).map_err(io)?;
    let staging = tempfile::Builder::new()
        .prefix("planche-")
        .tempdir_in(directory)
        .map_err(io)?;
    let path = staging.path().join(filename);
    let mut file = fs::File::create(&path).map_err(io)?;
    file.write_all(bytes).map_err(io)?;
    file.sync_all().map_err(io)?;
    validate(&path, bytes, version, kind)?;
    if kind == UpdateKind::Appimage {
        file.set_permissions(fs::Permissions::from_mode(0o700))
            .map_err(io)?;
    }
    drop(file);

    let result = path
        .to_str()
        .ok_or_else(|| Error::Update("update path is not valid UTF-8".into()))?
        .to_owned();
    staging.keep();

    Ok(result)
}

pub(super) fn validate(path: &Path, bytes: &[u8], version: &str, kind: UpdateKind) -> Result<()> {
    let valid = match kind {
        UpdateKind::Appimage => {
            bytes.len() >= 20
                && bytes[..6] == *b"\x7fELF\x02\x01"
                && bytes[8..11] == *b"AI\x02"
                && u16::from_le_bytes([bytes[18], bytes[19]]) == 62
        }
        UpdateKind::Deb if bytes.starts_with(b"!<arch>\n") => {
            let metadata = Command::new("dpkg-deb")
                .args(["--field"])
                .arg(path)
                .args(["Package", "Version", "Architecture"])
                .output()
                .map_err(|_| {
                    Error::Update("Install dpkg to validate the downloaded Debian package".into())
                })?;
            let success = metadata.status.success();
            let metadata = String::from_utf8_lossy(&metadata.stdout);

            metadata.lines().any(|line| line == "Package: planche")
                && metadata
                    .lines()
                    .any(|line| line == format!("Version: {version}"))
                && metadata.lines().any(|line| line == "Architecture: amd64")
                && success
        }
        _ => false,
    };

    if !valid {
        return Err(Error::Update(
            "downloaded package does not match this platform or version".into(),
        ));
    }

    Ok(())
}

pub(super) fn open_download(path: &Path) -> Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| Error::Update("invalid update path".into()))?;
    let status = Command::new("xdg-open")
        .arg(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(io)?;

    if !status.success() {
        return Err(Error::Update(
            "Could not open the download folder; use the displayed path".into(),
        ));
    }

    Ok(())
}

fn io(error: std::io::Error) -> Error {
    Error::Update(error.to_string())
}

#[cfg(test)]
#[path = "linux.test.rs"]
mod tests;
