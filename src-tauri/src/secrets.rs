//! Profile passwords and tokens, kept in the OS credential store
//! (macOS Keychain / Windows Credential Manager).

use zeroize::Zeroizing;

use crate::error::Result;

const SERVICE: &str = "com.unionnet.lokilog";

/// A password or token; its buffer is overwritten with zeros when dropped.
pub type Secret = Zeroizing<String>;

fn entry(profile_id: i64) -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(SERVICE, &format!("profile-{profile_id}"))?)
}

pub fn get(profile_id: i64) -> Result<Option<Secret>> {
    match entry(profile_id)?.get_password() {
        Ok(s) => Ok(Some(Zeroizing::new(s))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn set(profile_id: i64, secret: &str) -> Result<()> {
    Ok(entry(profile_id)?.set_password(secret)?)
}

pub fn delete(profile_id: i64) -> Result<()> {
    match entry(profile_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}
