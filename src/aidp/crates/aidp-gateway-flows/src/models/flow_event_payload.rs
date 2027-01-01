use serde::Serialize;

/// The bus payload of a flow run event.
#[derive(Serialize, Debug)]
pub struct FlowEventPayload<'a> {
    pub key: &'a str,
    pub flow: &'a str,
    pub version: u32,
    pub status: &'a str,
    pub current: Option<&'a str>,
    pub step: Option<&'a str>,
    pub phase: Option<&'a str>,
    pub detail: Option<&'a str>,
}
