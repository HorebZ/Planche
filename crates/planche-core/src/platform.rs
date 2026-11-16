use std::io;
use std::path::PathBuf;

pub(crate) mod clipboard;

pub(crate) fn data_dir() -> io::Result<PathBuf> {
    data_dir_from(
        std::env::var_os("HOME").map(PathBuf::from),
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
    )
}

fn data_dir_from(home: Option<PathBuf>, xdg_data: Option<PathBuf>) -> io::Result<PathBuf> {
    if cfg!(target_os = "linux")
        && let Some(path) = xdg_data.filter(|path| path.is_absolute())
    {
        return Ok(path.join("dev.planche.app"));
    }

    let home = home
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::other("HOME must be an absolute path"))?;
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        home.join(".local/share")
    };

    // The database contains pending writes, so it belongs with persistent data, not XDG_CACHE_HOME.
    Ok(base.join("dev.planche.app"))
}

#[cfg(test)]
#[path = "platform.test.rs"]
mod tests;
