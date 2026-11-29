use serde::Serialize;

/// The payload of the `settings.changed` event.
#[derive(Debug, Clone, Serialize)]
pub struct SettingsChangedEvent {
    pub section: &'static str,
}
