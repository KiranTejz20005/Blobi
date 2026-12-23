use std::path::PathBuf;

/// `%APPDATA%\Blobi`: Electron's `userData` for productName "Blobi".
pub fn user_data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Blobi")
}

/// The pre-rename folder `%APPDATA%\DeskNotch`.
pub fn legacy_data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("DeskNotch")
}
