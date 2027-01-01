/// Why a Desk command failed; Studio receives the message as a string.
#[derive(Debug, thiserror::Error)]
pub enum DeskError {
    #[error("daemon injoignable")]
    Unreachable(#[source] Box<ureq::Error>),
    #[error("https non pris en charge par le Desk : utiliser http:// dans aidp-desk.json")]
    HttpsUnsupported,
    /// The daemon refused; its `error` text, else `HTTP <code>`.
    #[error("{0}")]
    Daemon(String),
    #[error("{0}")]
    Decode(#[from] serde_json::Error),
    #[error("réponse du daemon sans id")]
    MissingId,
    #[error("terminal inconnu")]
    UnknownTerminal,
    #[error("{0}")]
    Window(#[from] tauri::Error),
    #[error("{0}")]
    Opener(#[from] tauri_plugin_opener::Error),
    #[error("{0}")]
    Url(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Path(&'static str),
    #[error("route invalide")]
    InvalidRoute,
    #[error("fenêtre principale absente")]
    NoMainWindow,
    #[error("fenêtre cible invalide")]
    InvalidTarget,
    #[error("fenêtre cible absente")]
    NoTargetWindow,
    #[error("adresse invalide")]
    InvalidAddress,
    #[error("seules les adresses http(s) sont autorisées")]
    NotHttp,
    #[error("navigateur fermé")]
    BrowserClosed,
    #[error("adresse absente")]
    MissingAddress,
    #[error("action inconnue")]
    UnknownAction,
}

impl serde::Serialize for DeskError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
#[path = "../tests/unit/desk_error_tests.rs"]
mod tests;
