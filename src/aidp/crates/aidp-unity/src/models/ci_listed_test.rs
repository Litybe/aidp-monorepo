use serde::{Deserialize, Serialize};

/// A test a run announces, with the class that holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CiListedTest {
    pub name: String,
    pub group: String,
}
