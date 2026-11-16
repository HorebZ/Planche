use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

use crate::{Error, Result};

#[cfg_attr(target_os = "macos", path = "credentials/macos.rs")]
#[cfg_attr(target_os = "linux", path = "credentials/linux.rs")]
mod backend;

pub(super) use backend::{delete, read, write};

pub(super) fn lock() -> Result<File> {
    let path = crate::platform::data_dir()
        .map_err(storage_error)?
        .join("auth/session.lock");

    lock_at(&path)
}

fn lock_at(path: &Path) -> Result<File> {
    let dir = path
        .parent()
        .ok_or_else(|| Error::Credentials("invalid session path".into()))?;

    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(storage_error)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(storage_error)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(storage_error)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(storage_error)?;
    file.lock().map_err(storage_error)?;

    Ok(file)
}

fn decode(bytes: &[u8]) -> Result<String> {
    let token = std::str::from_utf8(bytes)
        .map_err(|_| Error::Credentials("saved token is not valid UTF-8; sign in again".into()))?
        .trim();

    if token.is_empty() {
        return Err(Error::Credentials(
            "saved token is empty; sign in again".into(),
        ));
    }

    Ok(token.to_owned())
}

fn storage_error(error: std::io::Error) -> Error {
    Error::Credentials(error.to_string())
}

#[cfg(test)]
#[path = "credentials.test.rs"]
mod tests;
