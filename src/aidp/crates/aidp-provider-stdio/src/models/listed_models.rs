use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use aidp_agents::models::enums::agent_error::AgentError;
use aidp_util::sync::lock;

/// The models a CLI printed, read once in the background.
pub struct ListedModels<T> {
    /// What that run printed, empty until it is done.
    pub models: Arc<Mutex<Vec<T>>>,
    /// True once that run was started.
    pub started: Arc<AtomicBool>,
}

impl<T> Default for ListedModels<T> {
    fn default() -> Self {
        Self {
            models: Arc::default(),
            started: Arc::default(),
        }
    }
}

/// The program that lists the models and the environment to give it.
pub type Launch = (PathBuf, BTreeMap<String, String>);

/// Runs a CLI with an environment and reads the models it prints.
pub type Lister<T> = fn(&Path, &[(String, String)]) -> Option<Vec<T>>;

impl<T: Clone + Send + 'static> ListedModels<T> {
    /// Keeps `models`, read by a refresh: no background run is needed after it.
    pub fn store(&self, models: Vec<T>) {
        self.started.store(true, Ordering::SeqCst);
        *lock(&self.models) = models;
    }

    /// The models listed so far; the first call starts `list` on `launch` in the background, and a
    /// failed run is logged as `failed` and tried again by a later call.
    pub fn listed_or_start(
        &self,
        failed: &'static str,
        launch: impl FnOnce() -> Result<Launch, AgentError>,
        list: Lister<T>,
    ) -> Vec<T> {
        if !self.started.swap(true, Ordering::SeqCst) {
            match launch() {
                Ok((program, env)) => {
                    let listed = Arc::clone(&self.models);
                    let started = Arc::clone(&self.started);
                    let env: Vec<(String, String)> = env.into_iter().collect();
                    std::thread::spawn(move || match list(&program, &env) {
                        Some(models) => *lock(&listed) = models,
                        None => {
                            started.store(false, Ordering::SeqCst);
                            tracing::warn!("{failed}");
                        }
                    });
                }
                Err(error) => {
                    self.started.store(false, Ordering::SeqCst);
                    tracing::warn!(%error, "{failed}");
                }
            }
        }
        lock(&self.models).clone()
    }
}
