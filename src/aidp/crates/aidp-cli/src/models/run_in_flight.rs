/// The `run-in-flight` marker: the run underway in a repo.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RunInFlight {
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub run_dir: String,
    pub run_id: String,
}
