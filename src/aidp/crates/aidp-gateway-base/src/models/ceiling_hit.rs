/// A ceiling a ticket reached, with the question to put to the human.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CeilingHit {
    pub what: &'static str,
    pub used: u64,
    pub limit: u64,
    pub prompt: String,
}
