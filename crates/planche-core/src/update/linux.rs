use crate::{Error, Result};

pub(super) fn install(_bytes: &[u8], _version: &str) -> Result<()> {
    // shortcut: Linux packages need their own installation flow in #80.
    Err(Error::Update(
        "Update installation is not available in this Linux build yet".into(),
    ))
}

#[cfg(test)]
#[path = "linux.test.rs"]
mod tests;
