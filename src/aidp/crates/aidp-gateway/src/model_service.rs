//! The one embedding model of the machine: owned by the daemon, loaded and unloaded on request.
//!
//! Every other process embeds through `POST /api/embed`; dropping the model frees its memory.

use crate::bus::Bus;
use crate::models::constants::model_service::{
    COVERAGE_POLL_SECS, COVERAGE_THREAD, DEFAULT_IDLE_UNLOAD_MINUTES, EVENT_MEMORY_MODEL,
    IDLE_CHECK_SECS, IDLE_THREAD, MODEL_LOAD_PANIC, MODEL_LOAD_THREAD, MODEL_THREAD_FAILED,
    RELOAD_POLL_MILLIS,
};
use crate::models::model_settings_file::ModelSettingsFile;
use crate::sync::lock;
use aidp_memory::models::constants::paths::{MEMORY_DIR, MODEL_SETTINGS_FILE};
use aidp_memory::models::enums::model_state::ModelState;
use aidp_memory::models::model_chunks::ModelChunks;
use aidp_memory::models::model_status_body::ModelStatusBody;
use aidp_memory::{
    model_dir, model_weights_bytes, resolve_model, Embedder, MemoryError, Model2VecEmbedder,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// Finds and loads the model; replaced by a fake in tests.
pub trait ModelLoader: Send + Sync {
    /// Whether the model files are on disk.
    fn installed(&self, gateway_dir: &Path) -> bool;
    /// Size of the weights file, the RAM estimate.
    fn weights_bytes(&self, gateway_dir: &Path) -> Option<u64>;
    /// Reads the model into memory; the message of a failure is shown to the operator.
    fn load(&self, gateway_dir: &Path) -> Result<Arc<dyn Embedder>, String>;
}

/// Loads the Model2Vec folder under the gateway directory.
pub struct DiskModelLoader;

impl ModelLoader for DiskModelLoader {
    fn installed(&self, gateway_dir: &Path) -> bool {
        resolve_model(gateway_dir).is_some()
    }

    fn weights_bytes(&self, gateway_dir: &Path) -> Option<u64> {
        model_weights_bytes(gateway_dir)
    }

    fn load(&self, gateway_dir: &Path) -> Result<Arc<dyn Embedder>, String> {
        let dir = resolve_model(gateway_dir).ok_or_else(|| {
            MemoryError::NotFound(model_dir(gateway_dir).display().to_string()).to_string()
        })?;
        Model2VecEmbedder::load(&dir)
            .map(|model| Arc::new(model) as Arc<dyn Embedder>)
            .map_err(|error| error.to_string())
    }
}

/// Reads how many chunks hold a vector of the model.
pub type CoverageSource = Arc<dyn Fn() -> ModelChunks + Send + Sync>;

#[derive(Default)]
struct CoverageCache {
    chunks: ModelChunks,
    refreshed_at: Option<Instant>,
}

struct Inner {
    state: ModelState,
    embedder: Option<Arc<dyn Embedder>>,
    loaded_at: Option<String>,
    error: Option<String>,
    dim: Option<usize>,
    /// The configured model name at the time of the last start; what the service really runs.
    model: Option<String>,
    generation: u64,
    last_used: Instant,
    idle_unloaded: bool,
}

fn configured_model() -> String {
    aidp_core::settings::current()
        .agents
        .embedding_model()
        .to_string()
}

/// How long a running model may stay unused, and how often that is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdlePolicy {
    pub idle: Duration,
    pub check: Duration,
}

/// State machine `stopped -> loading -> running | error`, back to `stopped` on stop.
pub struct ModelService {
    gateway_dir: PathBuf,
    bus: Arc<Bus>,
    loader: Arc<dyn ModelLoader>,
    coverage: Mutex<Option<CoverageSource>>,
    coverage_cache: Arc<Mutex<CoverageCache>>,
    coverage_refreshing: Arc<AtomicBool>,
    inner: Mutex<Inner>,
    me: Weak<ModelService>,
    idle_override: Mutex<Option<Option<IdlePolicy>>>,
}

impl ModelService {
    /// A stopped service over the model folder of `gateway_dir`.
    pub fn new(gateway_dir: &Path, bus: Arc<Bus>) -> Arc<Self> {
        Self::with_loader(gateway_dir, bus, Arc::new(DiskModelLoader))
    }

    /// A stopped service with its own loader.
    pub fn with_loader(
        gateway_dir: &Path,
        bus: Arc<Bus>,
        loader: Arc<dyn ModelLoader>,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            gateway_dir: gateway_dir.to_path_buf(),
            bus,
            loader,
            coverage: Mutex::new(None),
            coverage_cache: Arc::new(Mutex::new(CoverageCache::default())),
            coverage_refreshing: Arc::new(AtomicBool::new(false)),
            inner: Mutex::new(Inner {
                state: ModelState::Stopped,
                embedder: None,
                loaded_at: None,
                error: None,
                dim: None,
                model: None,
                generation: 0,
                last_used: Instant::now(),
                idle_unloaded: false,
            }),
            me: me.clone(),
            idle_override: Mutex::new(None),
        })
    }

    /// A service already running with the given embedder, for tests that need no load.
    pub fn running(gateway_dir: &Path, bus: Arc<Bus>, embedder: Arc<dyn Embedder>) -> Arc<Self> {
        let service = Self::new(gateway_dir, bus);
        {
            let mut inner = lock(&service.inner);
            inner.state = ModelState::Running;
            inner.dim = Some(embedder.dim());
            inner.model = Some(configured_model());
            inner.loaded_at = Some(chrono::Utc::now().to_rfc3339());
            inner.embedder = Some(embedder);
        }
        service
    }

    /// Where the chunk counts of the status come from.
    pub fn set_coverage(&self, source: CoverageSource) {
        *lock(&self.coverage) = Some(source);
    }

    /// Recomputes the chunk counts from the source and keeps them for the status, on the calling thread.
    pub fn refresh_coverage(&self) {
        let source = lock(&self.coverage).clone();
        if let Some(read) = source {
            store_coverage(&self.coverage_cache, read());
        }
    }

    fn refresh_coverage_in_background(&self) {
        let fresh = lock(&self.coverage_cache)
            .refreshed_at
            .is_some_and(|at| at.elapsed().as_secs() < COVERAGE_POLL_SECS);
        let Some(read) = lock(&self.coverage).clone() else {
            return;
        };
        if fresh || self.coverage_refreshing.swap(true, Ordering::SeqCst) {
            return;
        }
        let cache = self.coverage_cache.clone();
        let refreshing = self.coverage_refreshing.clone();
        let spawned = std::thread::Builder::new()
            .name(COVERAGE_THREAD.to_string())
            .spawn(move || {
                store_coverage(&cache, read());
                refreshing.store(false, Ordering::SeqCst);
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "coverage refresh thread not started");
            self.coverage_refreshing.store(false, Ordering::SeqCst);
        }
    }

    /// The model when it is running, which counts as a use. A model unloaded for being idle starts
    /// loading again and is `None` until it has.
    pub fn embedder(&self) -> Option<Arc<dyn Embedder>> {
        let reload = {
            let mut inner = lock(&self.inner);
            if inner.state == ModelState::Running {
                inner.last_used = Instant::now();
                return inner.embedder.clone();
            }
            inner.state == ModelState::Stopped && inner.idle_unloaded
        };
        if reload {
            if let Some(service) = self.me.upgrade() {
                service.start();
            }
        }
        None
    }

    /// Whether the model is loaded; unlike [`ModelService::embedder`] it counts as no use.
    pub fn is_running(&self) -> bool {
        lock(&self.inner).state == ModelState::Running
    }

    /// [`ModelService::embedder`], waiting up to `wait` for a model that is loading or reloading
    /// after an idle unload; for background jobs. A model stopped on purpose is `None` at once.
    pub fn embedder_waiting(&self, wait: Duration) -> Option<Arc<dyn Embedder>> {
        let deadline = crate::swr_cache::deadline_after(wait);
        loop {
            if let Some(embedder) = self.embedder() {
                return Some(embedder);
            }
            if lock(&self.inner).state != ModelState::Loading || Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(RELOAD_POLL_MILLIS));
        }
    }

    /// Replaces the idle policy read from `memory/model.json` (`None` never unloads); it applies
    /// to the next load.
    pub fn set_idle_policy(&self, policy: Option<IdlePolicy>) {
        *lock(&self.idle_override) = Some(policy);
    }

    fn idle_policy(&self) -> Option<IdlePolicy> {
        if let Some(policy) = *lock(&self.idle_override) {
            return policy;
        }
        let minutes = read_settings(&self.gateway_dir)
            .and_then(|settings| settings.idle_unload_minutes)
            .unwrap_or(DEFAULT_IDLE_UNLOAD_MINUTES);
        (minutes > 0).then(|| IdlePolicy {
            idle: Duration::from_secs(minutes.saturating_mul(60)),
            check: Duration::from_secs(IDLE_CHECK_SECS),
        })
    }

    fn watch_idle(self: &Arc<Self>, generation: u64) {
        let Some(policy) = self.idle_policy() else {
            return;
        };
        let service = self.clone();
        let spawned = std::thread::Builder::new()
            .name(IDLE_THREAD.to_string())
            .spawn(move || loop {
                std::thread::sleep(policy.check);
                let unloaded = {
                    let mut inner = lock(&service.inner);
                    if inner.generation != generation || inner.state != ModelState::Running {
                        return;
                    }
                    if inner.last_used.elapsed() < policy.idle {
                        continue;
                    }
                    inner.generation += 1;
                    inner.state = ModelState::Stopped;
                    inner.loaded_at = None;
                    inner.idle_unloaded = true;
                    inner.embedder.take()
                };
                tracing::info!("embedding model unloaded after being idle");
                drop(unloaded);
                service.publish();
                return;
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "embedding model idle watch not started");
        }
    }

    /// Starts loading on a background thread; `false` when the model is not installed.
    pub fn start(self: &Arc<Self>) -> bool {
        let generation = {
            let mut inner = lock(&self.inner);
            if matches!(inner.state, ModelState::Running | ModelState::Loading) {
                return true;
            }
            if !self.loader.installed(&self.gateway_dir) {
                return false;
            }
            inner.state = ModelState::Loading;
            inner.model = Some(configured_model());
            inner.error = None;
            inner.idle_unloaded = false;
            inner.generation += 1;
            inner.generation
        };
        self.publish();
        let service = self.clone();
        let spawned = std::thread::Builder::new()
            .name(MODEL_LOAD_THREAD.to_string())
            .spawn(move || {
                let outcome = crate::threads::guarded(MODEL_LOAD_THREAD, || {
                    service.loader.load(&service.gateway_dir)
                })
                .unwrap_or_else(|| Err(MODEL_LOAD_PANIC.to_string()));
                service.finish_load(generation, outcome);
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "embedding model load thread not started");
            self.finish_load(generation, Err(MODEL_THREAD_FAILED.to_string()));
        }
        true
    }

    fn finish_load(self: &Arc<Self>, generation: u64, outcome: Result<Arc<dyn Embedder>, String>) {
        let mut loaded = false;
        {
            let mut inner = lock(&self.inner);
            if inner.generation != generation || inner.state != ModelState::Loading {
                return;
            }
            match outcome {
                Ok(embedder) => {
                    inner.dim = Some(embedder.dim());
                    inner.embedder = Some(embedder);
                    inner.state = ModelState::Running;
                    inner.loaded_at = Some(chrono::Utc::now().to_rfc3339());
                    inner.last_used = Instant::now();
                    loaded = true;
                }
                Err(message) => {
                    tracing::warn!(error = %message, "embedding model not loaded");
                    inner.state = ModelState::Error;
                    inner.error = Some(message);
                }
            }
        }
        self.publish();
        if loaded {
            self.watch_idle(generation);
        }
    }

    /// Unloads the model, cancelling a load in progress; the memory is freed once in-flight users finish.
    pub fn stop(&self) {
        let released = {
            let mut inner = lock(&self.inner);
            inner.generation += 1;
            inner.state = ModelState::Stopped;
            inner.loaded_at = None;
            inner.model = None;
            inner.error = None;
            inner.idle_unloaded = false;
            inner.embedder.take()
        };
        drop(released);
        self.publish();
    }

    /// Whether the model loads when the daemon starts: the saved choice, else true when installed.
    pub fn autostart(&self) -> bool {
        read_settings(&self.gateway_dir)
            .map(|settings| settings.autostart)
            .unwrap_or_else(|| self.loader.installed(&self.gateway_dir))
    }

    /// Saves the autostart choice in `memory/model.json` and publishes the status.
    pub fn set_autostart(&self, autostart: bool) -> std::io::Result<()> {
        let dir = self.gateway_dir.join(MEMORY_DIR);
        std::fs::create_dir_all(&dir)?;
        let idle_unload_minutes =
            read_settings(&self.gateway_dir).and_then(|settings| settings.idle_unload_minutes);
        let text = serde_json::to_string_pretty(&ModelSettingsFile {
            autostart,
            idle_unload_minutes,
        })?;
        std::fs::write(dir.join(MODEL_SETTINGS_FILE), text)?;
        self.publish();
        Ok(())
    }

    /// Daemon start: loads the model when autostart is on and the model is installed.
    pub fn start_if_autostart(self: &Arc<Self>) {
        if self.autostart() {
            self.start();
        }
    }

    /// The status body of `GET /api/memory/model`.
    pub fn status(&self) -> ModelStatusBody {
        let (state, loaded_at, error, dim, loaded_model) = {
            let inner = lock(&self.inner);
            (
                inner.state,
                inner.loaded_at.clone(),
                inner.error.clone(),
                inner.dim,
                inner.model.clone(),
            )
        };
        self.refresh_coverage_in_background();
        let chunks = lock(&self.coverage_cache).chunks;
        let ram_bytes = matches!(state, ModelState::Loading | ModelState::Running)
            .then(|| self.loader.weights_bytes(&self.gateway_dir))
            .flatten();
        ModelStatusBody {
            model: loaded_model
                .filter(|_| matches!(state, ModelState::Loading | ModelState::Running))
                .unwrap_or_else(configured_model),
            installed: self.loader.installed(&self.gateway_dir),
            state,
            autostart: self.autostart(),
            dim,
            ram_bytes,
            loaded_at,
            error,
            chunks,
            path: model_dir(&self.gateway_dir).display().to_string(),
        }
    }

    fn publish(&self) {
        match serde_json::to_value(self.status()) {
            Ok(payload) => {
                self.bus.emit(EVENT_MEMORY_MODEL, payload);
            }
            Err(error) => tracing::warn!(%error, "model status event not serialised"),
        }
    }
}

fn store_coverage(cache: &Mutex<CoverageCache>, chunks: ModelChunks) {
    *lock(cache) = CoverageCache {
        chunks,
        refreshed_at: Some(Instant::now()),
    };
}

fn read_settings(gateway_dir: &Path) -> Option<ModelSettingsFile> {
    let text =
        std::fs::read_to_string(gateway_dir.join(MEMORY_DIR).join(MODEL_SETTINGS_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
#[path = "../tests/unit/model_service_tests.rs"]
mod tests;
