use serde::Serialize;

#[derive(Serialize)]
pub struct AcpEnvVariable {
    pub name: String,
    pub value: String,
}
