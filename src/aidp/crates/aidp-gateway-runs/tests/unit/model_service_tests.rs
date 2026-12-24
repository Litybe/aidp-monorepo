use super::*;
use aidp_testkit::TempWorkspace;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Weak;
use std::time::{Duration, Instant};

const FAKE_MODEL: &str = "fake-model";
const FAKE_DIM: usize = 4;
const FAKE_BYTES: u64 = 1024;
const LOAD_FAILURE: &str = "weights are corrupt";
const WAIT: Duration = Duration::from_secs(5);

struct FakeEmbedder;

impl Embedder for FakeEmbedder {
    fn model_id(&self) -> &str {
        FAKE_MODEL
    }

    fn dim(&self) -> usize {
        FAKE_DIM
    }

    fn embed(&self, texts: &[&str]) -> aidp_memory::Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|_| vec![1.0; FAKE_DIM]).collect())
    }
}

struct FakeLoader {
    installed: AtomicBool,
    fail: AtomicBool,
    gate: Mutex<Option<Receiver<()>>>,
    loaded: Mutex<Vec<Weak<dyn Embedder>>>,
}

impl FakeLoader {
    fn new(installed: bool) -> Arc<Self> {
        Arc::new(Self {
            installed: AtomicBool::new(installed),
            fail: AtomicBool::new(false),
            gate: Mutex::new(None),
            loaded: Mutex::new(Vec::new()),
        })
    }

    fn hold_loads(&self) -> Sender<()> {
        let (release, gate) = channel();
        *self.gate.lock().unwrap() = Some(gate);
        release
    }

    fn last_loaded(&self) -> Weak<dyn Embedder> {
        self.loaded.lock().unwrap().last().unwrap().clone()
    }
}

impl ModelLoader for FakeLoader {
    fn installed(&self, _: &Path) -> bool {
        self.installed.load(Ordering::SeqCst)
    }

    fn weights_bytes(&self, _: &Path) -> Option<u64> {
        Some(FAKE_BYTES)
    }

    fn load(&self, _: &Path) -> Result<Arc<dyn Embedder>, String> {
        if let Some(gate) = self.gate.lock().unwrap().take() {
            let _ = gate.recv_timeout(WAIT);
        }
        if self.fail.load(Ordering::SeqCst) {
            return Err(LOAD_FAILURE.to_string());
        }
        let embedder: Arc<dyn Embedder> = Arc::new(FakeEmbedder);
        self.loaded.lock().unwrap().push(Arc::downgrade(&embedder));
        Ok(embedder)
    }
}

fn service(gateway: &TempWorkspace, loader: &Arc<FakeLoader>) -> (Arc<ModelService>, Arc<Bus>) {
    let bus = Arc::new(Bus::new());
    (
        ModelService::with_loader(gateway.path(), bus.clone(), loader.clone()),
        bus,
    )
}

fn wait_for(service: &ModelService, state: ModelState) {
    let deadline = Instant::now() + WAIT;
    while service.status().state != state {
        assert!(
            Instant::now() < deadline,
            "never reached {state:?}: {:?}",
            service.status()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_until_freed(model: &Weak<dyn Embedder>) {
    let deadline = Instant::now() + WAIT;
    while model.upgrade().is_some() {
        assert!(Instant::now() < deadline, "the model is still alive");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The next `count` published states: an event follows its state change, so it is waited for.
fn next_states(events: &Receiver<Value>, count: usize) -> Vec<String> {
    let mut states = Vec::new();
    while states.len() < count {
        let event = events.recv_timeout(WAIT).expect("a state event");
        if event["type"] == EVENT_MEMORY_MODEL {
            states.push(event["data"]["state"].as_str().unwrap().to_string());
        }
    }
    states
}

#[test]
fn start_without_the_model_files_is_refused_and_nothing_loads() {
    let gateway = TempWorkspace::new("model-missing");
    let loader = FakeLoader::new(false);
    let (service, _) = service(&gateway, &loader);

    assert!(!service.start());

    let status = service.status();
    assert_eq!(status.state, ModelState::Stopped);
    assert!(!status.installed);
    assert!(service.embedder().is_none());
}

#[test]
fn start_loads_in_the_background_and_publishes_each_state() {
    let gateway = TempWorkspace::new("model-start");
    let loader = FakeLoader::new(true);
    let (service, bus) = service(&gateway, &loader);
    let events = bus.subscribe();

    assert!(service.start());
    wait_for(&service, ModelState::Running);

    let status = service.status();
    assert_eq!(status.dim, Some(FAKE_DIM));
    assert_eq!(status.ram_bytes, Some(FAKE_BYTES));
    assert!(status.loaded_at.is_some());
    assert_eq!(status.error, None);
    assert_eq!(service.embedder().unwrap().model_id(), FAKE_MODEL);
    assert_eq!(next_states(&events, 2), ["loading", "running"]);
}

#[test]
fn a_second_start_while_running_loads_nothing_more() {
    let gateway = TempWorkspace::new("model-twice");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    service.start();
    wait_for(&service, ModelState::Running);

    assert!(service.start());

    assert_eq!(loader.loaded.lock().unwrap().len(), 1);
}

#[test]
fn stop_drops_the_model_so_its_memory_is_freed() {
    let gateway = TempWorkspace::new("model-stop");
    let loader = FakeLoader::new(true);
    let (service, bus) = service(&gateway, &loader);
    let events = bus.subscribe();
    service.start();
    assert_eq!(next_states(&events, 2), ["loading", "running"]);
    let weak = loader.last_loaded();
    assert!(weak.upgrade().is_some());

    service.stop();

    assert!(weak.upgrade().is_none(), "the model is still alive");
    let status = service.status();
    assert_eq!(status.state, ModelState::Stopped);
    assert_eq!(status.ram_bytes, None);
    assert_eq!(status.loaded_at, None);
    assert!(service.embedder().is_none());
    assert_eq!(next_states(&events, 1), ["stopped"]);
}

#[test]
fn a_failed_load_is_an_error_state_that_a_new_start_can_recover_from() {
    let gateway = TempWorkspace::new("model-error");
    let loader = FakeLoader::new(true);
    let (service, bus) = service(&gateway, &loader);
    let events = bus.subscribe();
    loader.fail.store(true, Ordering::SeqCst);

    service.start();
    wait_for(&service, ModelState::Error);

    assert_eq!(service.status().error.as_deref(), Some(LOAD_FAILURE));
    assert!(service.embedder().is_none());
    assert_eq!(next_states(&events, 2), ["loading", "error"]);

    loader.fail.store(false, Ordering::SeqCst);
    service.start();
    wait_for(&service, ModelState::Running);
    assert_eq!(service.status().error, None);
}

#[test]
fn stopping_during_a_load_discards_the_model_it_was_loading() {
    let gateway = TempWorkspace::new("model-cancel");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    let release = loader.hold_loads();

    service.start();
    assert_eq!(service.status().state, ModelState::Loading);
    service.stop();
    release.send(()).unwrap();

    let deadline = Instant::now() + WAIT;
    while loader.loaded.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "the load never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
    wait_until_freed(&loader.last_loaded());
    assert_eq!(service.status().state, ModelState::Stopped);
    assert!(service.embedder().is_none());
}

#[test]
fn autostart_defaults_to_the_presence_of_the_model_and_is_persisted() {
    let gateway = TempWorkspace::new("model-autostart");
    let installed = FakeLoader::new(true);
    let (first, _) = service(&gateway, &installed);
    assert!(first.autostart());

    first.set_autostart(false).unwrap();

    let (second, _) = service(&gateway, &installed);
    assert!(!second.autostart());
    assert!(!second.status().autostart);
    second.start_if_autostart();
    assert_eq!(second.status().state, ModelState::Stopped);
    let saved = std::fs::read_to_string(gateway.path().join("memory/model.json")).unwrap();
    assert!(saved.contains("\"autostart\": false"), "{saved}");

    let absent = TempWorkspace::new("model-autostart-absent");
    let (third, _) = service(&absent, &FakeLoader::new(false));
    assert!(!third.autostart());
}

#[test]
fn start_if_autostart_loads_the_model_when_the_choice_is_on() {
    let gateway = TempWorkspace::new("model-boot");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    service.set_autostart(true).unwrap();

    service.start_if_autostart();

    wait_for(&service, ModelState::Running);
}

#[test]
fn a_service_given_a_running_model_serves_it_at_once() {
    let gateway = TempWorkspace::new("model-given");
    let service =
        ModelService::running(gateway.path(), Arc::new(Bus::new()), Arc::new(FakeEmbedder));

    assert_eq!(service.status().state, ModelState::Running);
    assert_eq!(service.embedder().unwrap().dim(), FAKE_DIM);
}

const COVERAGE_TOTAL: usize = 12;
const COVERAGE_EMBEDDED: usize = 9;

#[test]
fn status_serves_the_cached_coverage_and_refreshes_it_in_the_background() {
    let gateway = TempWorkspace::new("model-coverage");
    let service =
        ModelService::running(gateway.path(), Arc::new(Bus::new()), Arc::new(FakeEmbedder));
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = reads.clone();
    service.set_coverage(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        ModelChunks {
            total: COVERAGE_TOTAL,
            embedded: COVERAGE_EMBEDDED,
            stale: 0,
        }
    }));

    let deadline = Instant::now() + WAIT;
    while service.status().chunks.total != COVERAGE_TOTAL {
        assert!(Instant::now() < deadline, "coverage never refreshed");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(service.status().chunks.embedded, COVERAGE_EMBEDDED);
    for _ in 0..5 {
        service.status();
    }
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

const SHORT_IDLE: Duration = Duration::from_millis(120);
const LONG_IDLE: Duration = Duration::from_secs(60);
const FAST_CHECK: Duration = Duration::from_millis(15);

fn idle_policy(idle: Duration) -> Option<IdlePolicy> {
    Some(IdlePolicy {
        idle,
        check: FAST_CHECK,
    })
}

#[test]
fn an_idle_model_is_unloaded_and_the_next_use_reloads_it() {
    let gateway = TempWorkspace::new("model-idle-unload");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    service.set_idle_policy(idle_policy(SHORT_IDLE));
    service.start();

    wait_for(&service, ModelState::Stopped);
    wait_until_freed(&loader.last_loaded());
    assert_eq!(service.status().loaded_at, None);

    service.set_idle_policy(None);
    assert!(
        service.embedder().is_none(),
        "the use that triggers the reload gets nothing"
    );
    wait_for(&service, ModelState::Running);
    assert_eq!(loader.loaded.lock().unwrap().len(), 2);
    assert!(service.embedder().is_some());
}

/// Each use restarts the idle clock that the unload reads.
#[test]
fn a_model_in_use_is_not_unloaded() {
    let gateway = TempWorkspace::new("model-idle-busy");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    service.set_idle_policy(idle_policy(LONG_IDLE));
    service.start();
    wait_for(&service, ModelState::Running);
    let last_used = || lock(&service.inner).last_used;
    let loaded = last_used();
    std::thread::sleep(FAST_CHECK * 2);
    assert!(service.is_running());
    assert_eq!(last_used(), loaded, "reading the state is no use");
    assert!(service.embedder().is_some());
    assert!(last_used() > loaded);
}

#[test]
fn a_model_kept_loaded_on_purpose_is_never_unloaded() {
    let gateway = TempWorkspace::new("model-idle-keep");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    service.set_idle_policy(None);
    service.start();
    wait_for(&service, ModelState::Running);
    std::thread::sleep(SHORT_IDLE * 3);
    assert_eq!(service.status().state, ModelState::Running);
}

#[test]
fn a_model_stopped_on_purpose_does_not_come_back_on_use() {
    let gateway = TempWorkspace::new("model-idle-stopped");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    service.start();
    wait_for(&service, ModelState::Running);
    service.stop();
    assert!(service.embedder().is_none());
    assert!(service.embedder_waiting(SHORT_IDLE).is_none());
    assert_eq!(service.status().state, ModelState::Stopped);
    assert_eq!(loader.loaded.lock().unwrap().len(), 1);
}

#[test]
fn a_background_job_waits_for_the_reload_after_an_idle_unload() {
    let gateway = TempWorkspace::new("model-idle-wait");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    service.set_idle_policy(idle_policy(SHORT_IDLE));
    service.start();
    wait_for(&service, ModelState::Stopped);
    service.set_idle_policy(None);
    assert!(service.embedder_waiting(WAIT).is_some());
}

#[test]
fn the_idle_choice_in_the_settings_file_survives_an_autostart_change() {
    let gateway = TempWorkspace::new("model-idle-settings");
    let loader = FakeLoader::new(true);
    let (service, _) = service(&gateway, &loader);
    let dir = gateway.path().join(MEMORY_DIR);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(MODEL_SETTINGS_FILE),
        r#"{"autostart": true, "idle_unload_minutes": 0}"#,
    )
    .unwrap();
    assert_eq!(service.idle_policy(), None);
    service.set_autostart(false).unwrap();
    let saved = read_settings(gateway.path()).unwrap();
    assert!(!saved.autostart);
    assert_eq!(saved.idle_unload_minutes, Some(0));
    std::fs::write(dir.join(MODEL_SETTINGS_FILE), r#"{"autostart": true}"#).unwrap();
    assert_eq!(
        service.idle_policy().map(|policy| policy.idle),
        Some(Duration::from_secs(DEFAULT_IDLE_UNLOAD_MINUTES * 60))
    );
}

/// Without the retained name the status would answer the newly configured model while the old one runs.
#[test]
fn a_running_service_reports_the_model_it_loaded_not_the_configured_one() {
    let previous = aidp_core::settings::current();
    let gateway = TempWorkspace::new("model-loaded-name");
    let mut settings = (*previous).clone();
    settings.agents.embedding_model = "loaded-model".to_string();
    aidp_core::settings::install(settings.clone());
    let service =
        ModelService::running(gateway.path(), Arc::new(Bus::new()), Arc::new(FakeEmbedder));
    settings.agents.embedding_model = "other-model".to_string();
    aidp_core::settings::install(settings);

    let running = service.status().model;
    service.stop();
    let stopped = service.status().model;
    aidp_core::settings::install((*previous).clone());

    assert_eq!(running, "loaded-model");
    assert_eq!(stopped, "other-model");
}
