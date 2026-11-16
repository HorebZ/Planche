use crate::{Error, Result};

// shortcut: refuse persistence until the Secret Service backend is implemented in #78.
fn unavailable() -> Error {
    Error::Credentials("Secure session storage is not available in this Linux build yet".into())
}

pub(crate) fn read() -> Result<String> {
    Err(unavailable())
}

pub(crate) fn write(_token: &str) -> Result<()> {
    Err(unavailable())
}

pub(crate) fn delete() -> Result<()> {
    Err(unavailable())
}

#[cfg(test)]
#[path = "linux.test.rs"]
mod tests;
