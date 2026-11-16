use std::collections::HashMap;

use dbus_secret_service_keyring_store::Store;
use keyring_core::{Entry, api::CredentialStoreApi};

use crate::{Error, Result};

const SERVICE: &str = "dev.planche.app.auth.v1";
const ACCOUNT: &str = "github.com";

fn entry() -> Result<Entry> {
    Store::new()
        .and_then(|store| {
            store.build(
                SERVICE,
                ACCOUNT,
                Some(&HashMap::from([("label", "Planche GitHub session")])),
            )
        })
        .map_err(storage_error)
}

pub(crate) fn read() -> Result<String> {
    let bytes = entry()?.get_secret().map_err(storage_error)?;

    super::decode(&bytes)
}

pub(crate) fn write(token: &str) -> Result<()> {
    entry()?.set_password(token).map_err(storage_error)
}

pub(crate) fn delete() -> Result<()> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
        Err(error) => Err(storage_error(error)),
    }
}

fn storage_error(error: keyring_core::Error) -> Error {
    // Provider errors can contain secret bytes or arbitrary D-Bus messages.
    match error {
        keyring_core::Error::NoEntry => Error::NotSignedIn,
        keyring_core::Error::NoStorageAccess(_) => Error::Credentials(
            "Keyring access was denied or cancelled. Unlock your keyring and retry.".into(),
        ),
        keyring_core::Error::Ambiguous(_) => Error::Credentials(
            "Multiple Planche sessions were found in the keyring. Resolve duplicate entries before retrying.".into(),
        ),
        keyring_core::Error::BadEncoding(_) | keyring_core::Error::BadDataFormat(_, _) => {
            Error::Credentials("The saved session is invalid; reconnect GitHub.".into())
        }
        _ => Error::Credentials(
            "Could not access Secret Service. Enable and unlock KWallet or GNOME Keyring, then retry.".into(),
        ),
    }
}

#[cfg(test)]
#[path = "linux.test.rs"]
mod tests;

#[cfg(test)]
#[path = "linux.integration.test.rs"]
mod integration_tests;
