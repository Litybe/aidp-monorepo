//! The daemon side of `aidp-memory`: the shared store, background re-indexing, the
//! ingestion of `memory-proposals.json` at the end of a run, and the bus listener that
//! triggers both. Failures here are logged, never raised to the run or the flow.

use crate::bus::Bus;
use crate::model_service::ModelService;
use crate::models::constants::model_service::{
    COVERAGE_MAX_AGE_SECS, RELOAD_WAIT_SECS, TRIGGER_EMBED_PENDING, WARM_UP_THREAD,
};
use crate::models::constants::ticket_text::{
    EVENT_DISPATCHER_TICK, TICKET_TEXT_BATCH, TICKET_TEXT_MAX_ROUNDS, TRIGGER_TICKET_TEXT,
};
use crate::models::memory_catch_up_report::MemoryCatchUpReport;
use crate::models::native_run_view::NativeRunView;
use crate::native_runs::{NativeRunManager, EVENT_RUN_ENDED};
use crate::projects::{Project, Projects};
use crate::store::{document_error_of, read_json_checked, write_text, UnreadableDocument};
use crate::sync::lock;
use crate::ticket_text_feed;
use aidp_core::knowledge::is_ticket_key;
use aidp_memory::embedding_index::{embed_projects, vector_counts};
use aidp_memory::models::constants::knowledge_proposals::{
    KNOWLEDGE_PROPOSALS_FILE, RUN_SOURCE_PREFIX,
};
use aidp_memory::models::constants::limits::INGEST_MAX_DEPTH;
use aidp_memory::models::constants::paths::{NOTES_DIR, PROPOSALS_FILE};
use aidp_memory::models::constants::schema::GLOBAL_PROJECT;
use aidp_memory::models::ingest_report::IngestReport;
use aidp_memory::models::knowledge_ingest_report::KnowledgeIngestReport;
use aidp_memory::models::model_chunks::ModelChunks;
use aidp_memory::models::ticket_text::TicketText;
use aidp_memory::ticket_text::index_ticket_texts;
use aidp_memory::vector_cache::{matrix_for, vector_generation};
use aidp_memory::{
    build_retriever, install_vault_glossary, Embedder, IndexOptions, IndexReport, IndexRoot,
    Indexer, KnowledgeIngestor, Memory, MemoryError, MemoryManager, MemoryStore, ProjectRef,
    Retriever, SharedEmbedder, Source,
};
use aidp_util::names::GIT_DIR;
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub use crate::models::constants::flow_actions::EVENT_FLOW_MERGED;
/// A proposal reached the store (ingestion of a run, or `POST /api/memory`).
pub const EVENT_MEMORY_PROPOSED: &str = "memory.proposed";
/// A memory changed status or content.
pub const EVENT_MEMORY_CHANGED: &str = "memory.changed";
/// A re-index finished (or failed).
pub const EVENT_RAG_REINDEXED: &str = "rag.reindexed";
/// Knowledge notes were written, merged, inboxed, rewritten or superseded from a run.
pub const EVENT_KNOWLEDGE_CHANGED: &str = "knowledge.changed";

const MEMORY_DIR: &str = "memory";
const LEDGER_FILE: &str = "ingested.json";
const SCRATCH_DIR: &str = "ingest-tmp";
const LISTENER_THREAD: &str = "memory-listener";
const INGEST_THREAD: &str = "memory-ingest";
const REINDEX_THREAD: &str = "memory-reindex";
const CATCH_UP_THREAD: &str = "memory-catch-up";
const CATCH_UP_DAYS: i64 = 30;
const CATCH_UP_MAX_RUNS: usize = 200;
const TRIGGER_RUN: &str = "run";
const TRIGGER_CATCH_UP: &str = "catch-up";
/// Sources a finished run can change: its knowledge notes.
pub const RUN_SOURCES: [Source; 1] = [Source::Knowledge];
const ISSUE_PREFIX: &str = "GH-";
const KNOWLEDGE_PREFIX: &str = "Knowledge";
/// Sources a merge refreshes: the ones a merged change can alter.
pub const MERGE_SOURCES: [Source; 3] = [Source::Code, Source::Doc, Source::Bible];

/// The unreadable-document report of the ingestion ledger under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<BTreeMap<String, bool>>(state_dir, &format!("{MEMORY_DIR}/{LEDGER_FILE}"))
}

/// One re-index to run in the background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReindexJob {
    pub project: ProjectRef,
    /// Empty: every file source.
    pub sources: Vec<Source>,
    pub full: bool,
    /// Why it runs: `api` or `merge`.
    pub trigger: String,
    /// Only embed the chunks that lack a vector, in every project; nothing is re-read from disk.
    pub embed_only: bool,
    /// Only index the ticket texts waiting in the state database; nothing is read from disk.
    pub ticket_text: bool,
}

impl ReindexJob {
    /// Whether `other` would index the same project and sources; the trigger only says why.
    fn same_work(&self, other: &ReindexJob) -> bool {
        self.project == other.project
            && self.sources == other.sources
            && self.embed_only == other.embed_only
            && self.ticket_text == other.ticket_text
    }
}

/// What `enqueue_reindex` did with a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enqueued {
    /// A worker thread was started for it.
    Started,
    /// A worker is running; the job waits behind it.
    Queued,
    /// A job for the same project and sources already waits; a full one upgrades it.
    Duplicate,
    /// The worker thread could not be started: nothing will be re-indexed.
    NotStarted,
}

#[derive(Default)]
struct Queue {
    running: bool,
    jobs: VecDeque<ReindexJob>,
}

/// Facts about a finished run that complete the references of its proposals.
#[derive(Debug, Clone)]
pub struct RunFacts {
    pub run_id: String,
    pub run_dir: PathBuf,
    pub issue: Option<String>,
    pub pr: Option<u64>,
}

type CoverageMemo = ((i64, i64), Instant, ModelChunks);

/// The shared memory store of the daemon, opened once, with its background work.
pub struct MemoryHub {
    state_dir: PathBuf,
    vault_root: PathBuf,
    bus: Arc<Bus>,
    store: Mutex<Option<Arc<MemoryStore>>>,
    queue: Mutex<Queue>,
    ledger: Mutex<()>,
    ingest_gate: Mutex<()>,
    model: Arc<ModelService>,
    coverage_memo: Mutex<Option<CoverageMemo>>,
    projects: Mutex<Option<Arc<Projects>>>,
}

impl MemoryHub {
    /// `state_dir` is the gateway directory (`memory/memory.db` lives under it); the model starts stopped.
    pub fn new(state_dir: &Path, vault_root: &Path, bus: Arc<Bus>) -> Arc<Self> {
        let model = ModelService::new(state_dir, bus.clone());
        Self::with_model(state_dir, vault_root, bus, model)
    }

    /// Like [`MemoryHub::new`] with the embedding model given, already running, instead of loaded from disk.
    pub fn with_embedder(
        state_dir: &Path,
        vault_root: &Path,
        bus: Arc<Bus>,
        embedder: Option<Arc<dyn Embedder>>,
    ) -> Arc<Self> {
        let model = match embedder {
            Some(embedder) => ModelService::running(state_dir, bus.clone(), embedder),
            None => ModelService::new(state_dir, bus.clone()),
        };
        Self::with_model(state_dir, vault_root, bus, model)
    }

    /// Like [`MemoryHub::new`] over the model service the daemon shares with the native runs.
    pub fn with_model(
        state_dir: &Path,
        vault_root: &Path,
        bus: Arc<Bus>,
        model: Arc<ModelService>,
    ) -> Arc<Self> {
        if !vault_root.as_os_str().is_empty() {
            install_vault_glossary(vault_root);
        }
        let hub = Arc::new(Self {
            state_dir: state_dir.to_path_buf(),
            vault_root: vault_root.to_path_buf(),
            bus,
            store: Mutex::new(None),
            queue: Mutex::new(Queue::default()),
            ledger: Mutex::new(()),
            ingest_gate: Mutex::new(()),
            model: model.clone(),
            coverage_memo: Mutex::new(None),
            projects: Mutex::new(None),
        });
        let weak = Arc::downgrade(&hub);
        model.set_coverage(Arc::new(move || {
            weak.upgrade()
                .map(|hub| hub.chunk_coverage())
                .unwrap_or_default()
        }));
        hub
    }

    /// The model service of the daemon: the only place the embedding model is loaded.
    pub fn model(&self) -> &Arc<ModelService> {
        &self.model
    }

    /// Loads the vector matrix of every registered project on a background thread, so that the
    /// first search does not pay for the disk. Nothing to do when the model is stopped.
    pub fn spawn_warm_vectors(self: &Arc<Self>, projects: Vec<Project>) {
        let hub = self.clone();
        let spawned = std::thread::Builder::new()
            .name(WARM_UP_THREAD.to_string())
            .spawn(move || {
                let Some(embedder) = hub.worker_embedder() else {
                    return;
                };
                let outcome = hub.store().and_then(|store| {
                    for project in &projects {
                        matrix_for(&store, &project.name, embedder.model_id(), embedder.dim())?;
                    }
                    Ok(())
                });
                if let Err(error) = outcome {
                    tracing::warn!(%error, "vector matrices not preloaded");
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "vector warm up not started");
        }
    }

    /// The embedding model when it is running; `None` otherwise, and search is lexical.
    pub fn embedder(&self) -> Option<Arc<dyn Embedder>> {
        self.model.embedder()
    }

    /// [`MemoryHub::embedder`] for background work: waits for a model reloading after an idle unload.
    fn worker_embedder(&self) -> Option<Arc<dyn Embedder>> {
        self.model
            .embedder_waiting(std::time::Duration::from_secs(RELOAD_WAIT_SECS))
    }

    fn chunk_coverage(&self) -> ModelChunks {
        let generation = self
            .store()
            .and_then(|store| {
                store.read(|connection| {
                    let newest: i64 = connection.query_row(
                        "SELECT COALESCE(MAX(rowid), 0) FROM chunks",
                        [],
                        |row| row.get(0),
                    )?;
                    Ok((vector_generation(connection)?, newest))
                })
            })
            .ok();
        let mut memo = lock(&self.coverage_memo);
        if let (Some((seen, at, chunks)), Some(generation)) = (memo.as_ref(), generation) {
            if *seen == generation && at.elapsed().as_secs() < COVERAGE_MAX_AGE_SECS {
                return *chunks;
            }
        }
        let model = aidp_core::settings::current()
            .agents
            .embedding_model()
            .to_string();
        let counts = self
            .store()
            .and_then(|store| store.read(|connection| vector_counts(connection, &model)));
        let chunks = match counts {
            Ok((embedded, stale, total)) => ModelChunks {
                total,
                embedded,
                stale,
            },
            Err(_) => return ModelChunks::default(),
        };
        if let Some(generation) = generation {
            *memo = Some((generation, Instant::now(), chunks));
        }
        chunks
    }

    /// The retriever the CLI builds: hybrid when the model is installed, BM25 otherwise.
    pub fn retriever<'a>(
        &self,
        store: &'a MemoryStore,
        project_root: Option<PathBuf>,
        lexical: bool,
    ) -> Box<dyn Retriever + 'a> {
        let embedder = self
            .embedder()
            .filter(|_| !lexical)
            .map(|shared| Box::new(SharedEmbedder(shared)) as Box<dyn Embedder>);
        build_retriever(store, project_root, embedder)
    }

    /// Gives the memory chunks of the project and of `_global` their vectors; failures are logged.
    pub fn embed_memories(&self, project: &ProjectRef) {
        let Some(embedder) = self.worker_embedder() else {
            return;
        };
        let outcome = self.store().and_then(|store| {
            embed_projects(
                &store,
                embedder.as_ref(),
                &[project.key.as_str(), GLOBAL_PROJECT],
                Some(Source::Memory),
            )
        });
        if let Err(error) = outcome {
            tracing::warn!(%error, "memory vectors not refreshed");
        }
    }

    /// Checkpoints the memory database when it was opened; nothing otherwise.
    pub fn checkpoint(&self) -> Result<(), MemoryError> {
        let store = lock(&self.store).clone();
        store.map_or(Ok(()), |store| store.checkpoint())
    }

    /// The store, opened on first use and then shared (one writer connection).
    pub fn store(&self) -> Result<Arc<MemoryStore>, MemoryError> {
        let mut slot = lock(&self.store);
        if let Some(store) = slot.as_ref() {
            return Ok(store.clone());
        }
        let store = Arc::new(MemoryStore::open_in(&self.state_dir)?);
        *slot = Some(store.clone());
        Ok(store)
    }

    /// The project key (registered name) and root of a registered project.
    pub fn project_ref(project: &Project) -> ProjectRef {
        ProjectRef {
            key: project.name.clone(),
            root: PathBuf::from(&project.path),
        }
    }

    pub fn emit_changed(&self, memory: &Memory, action: &str) {
        self.bus.emit(
            EVENT_MEMORY_CHANGED,
            json!({
                "id": memory.id,
                "project": memory.project,
                "status": memory.status.as_str(),
                "action": action,
            }),
        );
    }

    pub fn emit_proposed(&self, memory: &Memory) {
        self.bus.emit(
            EVENT_MEMORY_PROPOSED,
            json!({ "project": memory.project, "ids": [memory.id], "created": 1 }),
        );
    }

    /// Directories outside the project that feed `ticket` and `knowledge`.
    pub fn extra_roots(&self, project: &ProjectRef) -> Vec<IndexRoot> {
        if self.vault_root.as_os_str().is_empty() {
            return Vec::new();
        }
        let repo = &project.key;
        vec![IndexRoot {
            source: Source::Knowledge,
            dir: self.vault_root.join(KNOWLEDGE_PREFIX).join(repo),
            prefix: format!("{KNOWLEDGE_PREFIX}/{repo}"),
        }]
    }

    /// `<vault>/Knowledge/_global`, indexed as `knowledge` under the `_global` project.
    pub fn global_knowledge_root(&self) -> Option<IndexRoot> {
        if self.vault_root.as_os_str().is_empty() {
            return None;
        }
        Some(IndexRoot {
            source: Source::Knowledge,
            dir: self.vault_root.join(KNOWLEDGE_PREFIX).join(GLOBAL_PROJECT),
            prefix: format!("{KNOWLEDGE_PREFIX}/{GLOBAL_PROJECT}"),
        })
    }

    /// Brings the vault notes of a project in step with the database; failures are logged.
    pub fn sync_notes(&self, project: &ProjectRef) {
        if self.vault_root.as_os_str().is_empty() {
            return;
        }
        let dir = self
            .vault_root
            .join(KNOWLEDGE_PREFIX)
            .join(&project.key)
            .join(NOTES_DIR);
        let outcome = self
            .store()
            .and_then(|store| MemoryManager::new(&store).sync_vault(&project.key, &dir));
        match outcome {
            Ok(report) => {
                for rejection in &report.rejected {
                    tracing::warn!(file = %rejection.file, "memory note refused: {}", rejection.reason);
                }
            }
            Err(error) => tracing::warn!(%error, "memory notes not synchronised"),
        }
    }

    /// True while a re-index runs or waits.
    pub fn reindexing(&self) -> bool {
        let queue = lock(&self.queue);
        queue.running || !queue.jobs.is_empty()
    }

    /// Queues a re-index; one worker thread drains the queue, one job at a time.
    pub fn enqueue_reindex(self: &Arc<Self>, job: ReindexJob) -> Enqueued {
        let mut queue = lock(&self.queue);
        if let Some(pending) = queue
            .jobs
            .iter_mut()
            .find(|pending| pending.same_work(&job))
        {
            pending.full |= job.full;
            return Enqueued::Duplicate;
        }
        queue.jobs.push_back(job);
        if queue.running {
            return Enqueued::Queued;
        }
        queue.running = true;
        let hub = self.clone();
        let spawned = std::thread::Builder::new()
            .name(REINDEX_THREAD.to_string())
            .spawn(move || hub.drain_queue());
        if let Err(error) = spawned {
            tracing::warn!(%error, "memory re-index worker not started");
            queue.running = false;
            queue.jobs.clear();
            return Enqueued::NotStarted;
        }
        Enqueued::Started
    }

    fn drain_queue(&self) {
        loop {
            let job = {
                let mut queue = lock(&self.queue);
                match queue.jobs.pop_front() {
                    Some(job) => job,
                    None => {
                        queue.running = false;
                        return;
                    }
                }
            };
            let outcome = crate::threads::guarded(REINDEX_THREAD, || self.run_reindex(&job));
            let payload = match outcome {
                Some(Ok(report)) => reindex_payload(&job, &report),
                Some(Err(error)) => failure_payload(&job, &error.to_string()),
                None => failure_payload(&job, "the re-index panicked"),
            };
            if payload["ok"] == Value::Bool(false) {
                tracing::warn!(project = %job.project.key, "memory re-index failed: {}", payload["error"]);
            }
            let drained = {
                let mut queue = lock(&self.queue);
                let drained = queue.jobs.is_empty();
                queue.running = !drained;
                drained
            };
            self.bus.emit(EVENT_RAG_REINDEXED, payload);
            if drained {
                return;
            }
        }
    }

    fn run_reindex(&self, job: &ReindexJob) -> Result<IndexReport, MemoryError> {
        let store = self.store()?;
        if job.embed_only {
            return self.run_embed_pending(&store);
        }
        if job.ticket_text {
            return self.run_ticket_text(&store);
        }
        let options = IndexOptions {
            sources: job.sources.clone(),
            full: job.full,
            extra_roots: self.extra_roots(&job.project),
            global_knowledge: self.global_knowledge_root(),
        };
        let embedder = self.worker_embedder();
        let mut indexer = Indexer::new(&store);
        if let Some(model) = embedder.as_deref() {
            indexer = indexer.with_embedder(model);
        }
        indexer.index(&job.project, &options)
    }

    fn run_embed_pending(&self, store: &MemoryStore) -> Result<IndexReport, MemoryError> {
        let started = std::time::Instant::now();
        let embedder = self.worker_embedder().ok_or_else(|| {
            MemoryError::Embedding("the embedding model is not running".to_string())
        })?;
        let projects: Vec<String> = store.read(|connection| {
            let mut statement = connection.prepare("SELECT DISTINCT project FROM chunks")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })?;
        let keys: Vec<&str> = projects.iter().map(String::as_str).collect();
        let embedded = embed_projects(store, embedder.as_ref(), &keys, None)?;
        Ok(IndexReport {
            embedded,
            duration_ms: started.elapsed().as_millis() as u64,
            ..IndexReport::default()
        })
    }

    /// The state database of the vault, `None` when the daemon serves no vault.
    fn ticket_database(&self) -> Option<Arc<aidp_state::StateDb>> {
        if self.vault_root.as_os_str().is_empty() {
            return None;
        }
        aidp_state::resolve_for_vault(&self.vault_root)
            .ok()
            .map(|(database, _)| database)
    }

    /// Indexes the ticket texts waiting in the state database, a batch at a time. Without the
    /// running model it does nothing and leaves them waiting.
    fn run_ticket_text(&self, store: &MemoryStore) -> Result<IndexReport, MemoryError> {
        let started = std::time::Instant::now();
        let mut report = IndexReport::default();
        let (Some(database), Some(embedder)) = (self.ticket_database(), self.worker_embedder())
        else {
            return Ok(report);
        };
        let projects = lock(&self.projects).clone();
        for _ in 0..TICKET_TEXT_MAX_ROUNDS {
            let batch = ticket_text_feed::read_batch(&database, TICKET_TEXT_BATCH)
                .map_err(|error| MemoryError::Embedding(error.to_string()))?;
            if batch.is_empty() {
                break;
            }
            let mut by_project: BTreeMap<String, Vec<TicketText>> = BTreeMap::new();
            for pending in &batch {
                let Some(text) = &pending.text else {
                    continue;
                };
                let project = projects
                    .as_ref()
                    .and_then(|projects| projects.get(&text.service))
                    .map_or_else(|| text.service.clone(), |project| project.name);
                by_project.entry(project).or_default().push(TicketText {
                    key: pending.key.clone(),
                    summary: text.summary.clone(),
                    body: text.body.clone(),
                });
            }
            for (project, texts) in by_project {
                let done = index_ticket_texts(store, embedder.as_ref(), &project, &texts)?;
                report.indexed += done.indexed;
                report.updated += done.updated;
                report.unchanged += done.unchanged;
                report.removed += done.legacy_removed;
                report.embedded += done.embedded;
            }
            ticket_text_feed::clear(&database, &batch)
                .map_err(|error| MemoryError::Embedding(error.to_string()))?;
        }
        report.duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(report)
    }

    /// Queues the indexing of the pending ticket texts.
    pub fn enqueue_ticket_text(self: &Arc<Self>) -> Enqueued {
        self.enqueue_reindex(ReindexJob {
            project: ProjectRef {
                key: GLOBAL_PROJECT.to_string(),
                root: PathBuf::new(),
            },
            sources: vec![Source::Ticket],
            full: false,
            trigger: TRIGGER_TICKET_TEXT.to_string(),
            embed_only: false,
            ticket_text: true,
        })
    }

    /// After a dispatcher tick: queues the indexing when ticket texts wait and the model runs.
    /// Without the running model nothing is read and nothing is queued.
    fn on_tick(self: &Arc<Self>) {
        if !self.model.is_running() {
            return;
        }
        if self
            .ticket_database()
            .is_some_and(|database| ticket_text_feed::has_pending(&database))
        {
            self.enqueue_ticket_text();
        }
    }

    /// Queues the text of every existing ticket for the index, once per database.
    fn seed_ticket_text(&self) {
        let Some(database) = self.ticket_database() else {
            return;
        };
        if let Err(error) = ticket_text_feed::seed_once(&database) {
            tracing::warn!(%error, "ticket texts not queued for the memory index");
        }
    }

    /// Queues the embedding of every chunk lacking a vector of the running model.
    pub fn enqueue_embed_pending(self: &Arc<Self>) -> Enqueued {
        self.enqueue_reindex(ReindexJob {
            project: ProjectRef {
                key: GLOBAL_PROJECT.to_string(),
                root: PathBuf::new(),
            },
            sources: Vec::new(),
            full: false,
            trigger: TRIGGER_EMBED_PENDING.to_string(),
            embed_only: true,
            ticket_text: false,
        })
    }

    /// Ingests what a run proposed: its memories (with the issue, pull request and run references
    /// completed) and its knowledge notes. Only the memory report is returned; knowledge failures are logged.
    pub fn ingest_run(
        &self,
        project: &ProjectRef,
        facts: &RunFacts,
    ) -> Result<IngestReport, MemoryError> {
        let memory = self.ingest_memory(project, facts)?;
        match self.ingest_knowledge(project, facts) {
            Ok(report) if report.changed() > 0 => tracing::info!(
                run = %facts.run_id,
                added = report.added,
                merged = report.merged,
                inboxed = report.inboxed,
                "knowledge notes ingested"
            ),
            Ok(_) => {}
            Err(error) => tracing::warn!(run = %facts.run_id, %error, "knowledge ingestion failed"),
        }
        Ok(memory)
    }

    /// Ingests every `memory-proposals.json` under the run folder that was not ingested yet.
    pub fn ingest_memory(
        &self,
        project: &ProjectRef,
        facts: &RunFacts,
    ) -> Result<IngestReport, MemoryError> {
        let _gate = lock(&self.ingest_gate);
        let store = self.store()?;
        let manager = MemoryManager::new(&store);
        let mut total = IngestReport::default();
        let mut ledger = self.read_ledger()?;
        let mut dirty = false;
        for file in files_named(&facts.run_dir, PROPOSALS_FILE) {
            let Ok(bytes) = std::fs::read(&file) else {
                continue;
            };
            let signature = signature_of(&file, &bytes);
            if ledger.contains_key(&signature) {
                continue;
            }
            let mut report =
                match self.ingest_file(&manager, &project.key, &project.key, &bytes, facts) {
                    Ok(report) => report,
                    Err(error) => {
                        if dirty {
                            self.write_ledger(&ledger);
                        }
                        return Err(error);
                    }
                };
            for rejection in &mut report.rejected {
                rejection.file = file.display().to_string();
            }
            if report.rejected.is_empty() {
                ledger.insert(signature, true);
                dirty = true;
            }
            total.files += report.files;
            total.created += report.created;
            total.deduplicated += report.deduplicated;
            total.activated += report.activated;
            total.rejected.extend(report.rejected);
        }
        if dirty {
            self.write_ledger(&ledger);
        }
        if total.files > 0 {
            self.sync_notes(project);
            for rejection in &total.rejected {
                tracing::warn!(file = %rejection.file, "memory proposals refused: {}", rejection.reason);
            }
            if total.created + total.deduplicated > 0 {
                self.bus.emit(
                    EVENT_MEMORY_PROPOSED,
                    json!({
                        "project": project.key,
                        "runId": facts.run_id,
                        "files": total.files,
                        "created": total.created,
                        "deduplicated": total.deduplicated,
                        "activated": total.activated,
                        "rejected": total.rejected.len(),
                    }),
                );
            }
        }
        Ok(total)
    }

    /// Ingests every `knowledge-proposals.json` under the run folder that was not ingested yet; needs a vault.
    pub fn ingest_knowledge(
        &self,
        project: &ProjectRef,
        facts: &RunFacts,
    ) -> Result<KnowledgeIngestReport, MemoryError> {
        let _gate = lock(&self.ingest_gate);
        let mut total = KnowledgeIngestReport::default();
        if self.vault_root.as_os_str().is_empty() {
            return Ok(total);
        }
        let files = files_named(&facts.run_dir, KNOWLEDGE_PROPOSALS_FILE);
        if files.is_empty() {
            return Ok(total);
        }
        let store = self.store()?;
        let embedder = self.worker_embedder();
        let mut ingestor =
            KnowledgeIngestor::new(&store, &self.vault_root, &project.key, &project.key);
        if let Some(model) = embedder.as_deref() {
            ingestor = ingestor.with_embedder(model);
        }
        let source = format!("{RUN_SOURCE_PREFIX}{}", facts.run_id);
        let mut ledger = self.read_ledger()?;
        let mut dirty = false;
        for file in files {
            let Ok(bytes) = std::fs::read(&file) else {
                continue;
            };
            let signature = signature_of(&file, &bytes);
            if ledger.contains_key(&signature) {
                continue;
            }
            let report = match ingestor.ingest_bytes(&file.display().to_string(), &bytes, &source) {
                Ok(report) => report,
                Err(error) => {
                    if dirty {
                        self.write_ledger(&ledger);
                    }
                    return Err(error);
                }
            };
            ledger.insert(signature, true);
            dirty = true;
            total.absorb(report);
        }
        if dirty {
            self.write_ledger(&ledger);
        }
        for rejection in &total.rejected {
            tracing::warn!(file = %rejection.file, "knowledge proposals refused: {}", rejection.reason);
        }
        if total.changed() > 0 {
            self.bus.emit(
                EVENT_KNOWLEDGE_CHANGED,
                json!({
                    "project": project.key,
                    "runId": facts.run_id,
                    "added": total.added,
                    "merged": total.merged,
                    "inboxed": total.inboxed,
                    "updated": total.updated,
                    "superseded": total.superseded,
                    "rejected": total.rejected.len(),
                }),
            );
        }
        Ok(total)
    }

    fn ticket_route(&self, repo: &str, issue: &str) -> Option<aidp_memory::Route> {
        if self.vault_root.as_os_str().is_empty() {
            return None;
        }
        let issue = aidp_memory::context::safe_issue(issue)?;
        let mirror = aidp_tickets::store::TicketStore::open(&self.vault_root)
            .ok()?
            .note_text(issue, repo)?;
        aidp_memory::context::ticket_route(&mirror)
    }

    fn ingest_file(
        &self,
        manager: &MemoryManager<'_>,
        repo: &str,
        project: &str,
        bytes: &[u8],
        facts: &RunFacts,
    ) -> Result<IngestReport, MemoryError> {
        let scratch = self
            .state_dir
            .join(MEMORY_DIR)
            .join(SCRATCH_DIR)
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&scratch)?;
        let target = scratch.join(PROPOSALS_FILE);
        std::fs::write(&target, complete_refs(bytes, facts))?;
        let route_of = |issue: &str| self.ticket_route(repo, issue);
        let report = manager.ingest_routed(project, &target, &route_of);
        let _ = std::fs::remove_dir_all(&scratch);
        report
    }

    fn ledger_path(&self) -> PathBuf {
        self.state_dir.join(MEMORY_DIR).join(LEDGER_FILE)
    }

    /// The signatures already ingested; an unreadable ledger is an error, never an empty one.
    fn read_ledger(&self) -> Result<BTreeMap<String, bool>, MemoryError> {
        let path = self.ledger_path();
        read_json_checked(&path)
            .map(Option::unwrap_or_default)
            .map_err(|error| MemoryError::Invalid(format!("{}: {error}", path.display())))
    }

    /// Merges this pass's signatures into the ledger on disk, re-read under the lock, so
    /// concurrent passes never drop each other's entries.
    fn write_ledger(&self, ledger: &BTreeMap<String, bool>) {
        let _guard = lock(&self.ledger);
        let saved = self.read_ledger().map_err(anyhow::Error::from);
        let outcome = saved.and_then(|mut merged| {
            merged.extend(ledger.iter().map(|(key, value)| (key.clone(), *value)));
            write_text(&self.ledger_path(), &serde_json::to_string(&merged)?)
        });
        if let Err(error) = outcome {
            tracing::warn!(%error, "memory ingestion ledger not saved");
        }
    }

    /// Handles one bus event: `run.ended` ingests, `flow.merged` re-indexes.
    pub fn on_event(self: &Arc<Self>, event: &Value, runs: &NativeRunManager, projects: &Projects) {
        let data = &event["data"];
        match event["type"].as_str() {
            Some(EVENT_RUN_ENDED) => {
                if let Some(run_id) = data["runId"].as_str() {
                    self.on_run_ended(run_id, runs, projects);
                }
            }
            Some(EVENT_DISPATCHER_TICK) => self.on_tick(),
            Some(EVENT_FLOW_MERGED) => {
                if let Some(repo) = data["repo"].as_str() {
                    self.on_merged(repo, projects);
                }
            }
            _ => {}
        }
    }

    fn on_run_ended(self: &Arc<Self>, run_id: &str, runs: &NativeRunManager, projects: &Projects) {
        let Some(view) = runs.get(run_id) else {
            return;
        };
        let Some(project) = project_for_workspace(projects, &view.workspace) else {
            tracing::debug!(run = run_id, workspace = %view.workspace.display(), "run outside any project, memory skipped");
            return;
        };
        self.finish_run(project, &facts_of(&view));
    }

    /// Ingests what a finished run proposed, refreshes the memory vectors, then re-indexes its knowledge notes.
    pub fn finish_run(self: &Arc<Self>, project: ProjectRef, facts: &RunFacts) {
        if let Err(error) = self.ingest_run(&project, facts) {
            tracing::warn!(run = %facts.run_id, %error, "memory ingestion failed");
        }
        self.embed_memories(&project);
        let staled = self
            .store()
            .and_then(|store| MemoryManager::new(&store).gc(&project.key));
        match staled {
            Ok(stale) if !stale.is_empty() => self.sync_notes(&project),
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "memory gc failed"),
        }
        self.enqueue_reindex(ReindexJob {
            project,
            sources: RUN_SOURCES.to_vec(),
            full: false,
            trigger: TRIGGER_RUN.to_string(),
            embed_only: false,
            ticket_text: false,
        });
    }

    /// Ingests the runs of the last 30 days that ended while the daemon was down, then re-indexes each project once.
    pub fn catch_up(self: &Arc<Self>, projects: &Projects) -> MemoryCatchUpReport {
        let mut report = MemoryCatchUpReport::default();
        if self.vault_root.as_os_str().is_empty() {
            return report;
        }
        let since = Utc::now() - Duration::days(CATCH_UP_DAYS);
        for registered in projects.list() {
            let project = Self::project_ref(&registered);
            let repo = aidp_core::vault::repo_segment(&project.root);
            let Some(database) = aidp_state::resolve_for_vault(&self.vault_root)
                .ok()
                .map(|(database, _)| database)
            else {
                continue;
            };
            if aidp_core::run::count(&database, Some(&repo)).unwrap_or(0) == 0 {
                continue;
            }
            let ended = ended_runs(&database, &repo, since);
            report.projects += 1;
            for view in ended {
                report.runs += 1;
                let facts = facts_of(&view);
                match self.ingest_memory(&project, &facts) {
                    Ok(memory) => report.memory_files += memory.files,
                    Err(error) => {
                        tracing::warn!(run = %facts.run_id, %error, "catch-up ingestion failed")
                    }
                }
                match self.ingest_knowledge(&project, &facts) {
                    Ok(knowledge) => report.knowledge_files += knowledge.files,
                    Err(error) => {
                        tracing::warn!(run = %facts.run_id, %error, "catch-up knowledge failed")
                    }
                }
            }
            self.embed_memories(&project);
            self.enqueue_reindex(ReindexJob {
                project,
                sources: RUN_SOURCES.to_vec(),
                full: false,
                trigger: TRIGGER_CATCH_UP.to_string(),
                embed_only: false,
                ticket_text: false,
            });
        }
        report
    }

    /// Runs [`MemoryHub::catch_up`] on its own thread so the daemon starts at once.
    pub fn spawn_catch_up(self: &Arc<Self>, projects: Arc<Projects>) {
        *lock(&self.projects) = Some(projects.clone());
        self.seed_ticket_text();
        let hub = self.clone();
        let spawned = std::thread::Builder::new()
            .name(CATCH_UP_THREAD.to_string())
            .spawn(move || {
                crate::threads::guarded(CATCH_UP_THREAD, || {
                    let report = hub.catch_up(&projects);
                    tracing::info!(
                        projects = report.projects,
                        runs = report.runs,
                        memory_files = report.memory_files,
                        knowledge_files = report.knowledge_files,
                        "memory catch-up done"
                    );
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "memory catch-up not started");
        }
    }

    /// Re-indexes `code`, `doc` and `bible` of the project whose repository was merged.
    pub fn on_merged(self: &Arc<Self>, repo: &str, projects: &Projects) {
        let found = projects
            .list()
            .into_iter()
            .find(|project| aidp_core::vault::repo_segment(Path::new(&project.path)) == repo);
        let Some(project) = found else {
            return;
        };
        self.enqueue_reindex(ReindexJob {
            project: Self::project_ref(&project),
            sources: MERGE_SOURCES.to_vec(),
            full: false,
            trigger: "merge".to_string(),
            embed_only: false,
            ticket_text: false,
        });
    }

    /// Starts the thread that turns `run.ended` and `flow.merged` into ingestion and re-indexing.
    pub fn spawn_listener(self: &Arc<Self>, runs: Arc<NativeRunManager>, projects: Arc<Projects>) {
        *lock(&self.projects) = Some(projects.clone());
        let events = self.bus.subscribe();
        let hub = self.clone();
        let spawned = spawn_relay(events, move |event| {
            crate::threads::guarded(INGEST_THREAD, || hub.on_event(&event, &runs, &projects));
        });
        if let Err(error) = spawned {
            tracing::warn!(%error, "memory listener not started");
        }
    }
}

/// Runs `handle` on its own thread for the events memory reacts to, so that slow handling
/// never fills the bounded queue of `events`.
fn spawn_relay(
    events: Receiver<Value>,
    handle: impl FnMut(Value) + Send + 'static,
) -> std::io::Result<()> {
    let (work, pending) = channel::<Value>();
    std::thread::Builder::new()
        .name(INGEST_THREAD.to_string())
        .spawn(move || pending.into_iter().for_each(handle))?;
    std::thread::Builder::new()
        .name(LISTENER_THREAD.to_string())
        .spawn(move || {
            let wanted = events.into_iter().filter(|event| {
                matches!(
                    event["type"].as_str(),
                    Some(EVENT_RUN_ENDED | EVENT_DISPATCHER_TICK | EVENT_FLOW_MERGED)
                )
            });
            for event in wanted {
                if work.send(event).is_err() {
                    break;
                }
            }
        })?;
    Ok(())
}

fn reindex_payload(job: &ReindexJob, report: &IndexReport) -> Value {
    json!({
        "ok": true,
        "project": job.project.key,
        "trigger": job.trigger,
        "indexed": report.indexed,
        "updated": report.updated,
        "removed": report.removed,
        "unchanged": report.unchanged,
        "chunks": report.chunks,
        "embedded": report.embedded,
        "durationMs": report.duration_ms,
    })
}

fn failure_payload(job: &ReindexJob, error: &str) -> Value {
    json!({ "ok": false, "project": job.project.key, "trigger": job.trigger, "error": error })
}

fn files_named(run_dir: &Path, name: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walkdir_files(run_dir, name);
    files.sort();
    files
}

/// Files called `name` under `dir`, to the ingestion depth.
fn walkdir_files(dir: &Path, name: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, depth: usize, name: &str, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < INGEST_MAX_DEPTH {
                walk(&path, depth + 1, name, out);
            } else if kind.is_file() && entry.file_name() == name {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, 1, name, &mut out);
    out
}

/// The facts of a run, read from its record.
fn facts_of(view: &NativeRunView) -> RunFacts {
    let pr = crate::pr_workspace_holder::pr_number_of(&view.request.inputs);
    let pr_as_key = pr.map(|number| format!("{ISSUE_PREFIX}{number}"));
    let issue = view
        .request
        .ticket
        .as_deref()
        .or_else(|| {
            view.request
                .target
                .as_deref()
                .map(str::trim)
                .filter(|target| is_ticket_key(target) && pr_as_key.as_deref() != Some(*target))
        })
        .map(normalize_issue);
    RunFacts {
        run_id: view.run_id.clone(),
        run_dir: view.run_dir.clone(),
        issue,
        pr,
    }
}

/// The native runs of `repo` that ended after `since`, newest first, at most 200: one indexed query.
fn ended_runs(
    database: &aidp_state::StateDb,
    repo: &str,
    since: DateTime<Utc>,
) -> Vec<NativeRunView> {
    aidp_core::run::list_ended_since(database, repo, since.timestamp_millis(), CATCH_UP_MAX_RUNS)
        .unwrap_or_default()
        .iter()
        .filter_map(|record| serde_json::from_str::<NativeRunView>(record.native.as_deref()?).ok())
        .collect()
}

fn signature_of(path: &Path, bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    format!(
        "{}#{}",
        path.to_string_lossy().replace('\\', "/").to_lowercase(),
        digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

/// `214` and `#214` become `GH-214`; other keys are kept.
pub fn normalize_issue(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches('#');
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return format!("{ISSUE_PREFIX}{trimmed}");
    }
    trimmed.to_string()
}

/// Adds the issue, pull request and run references the proposals lack. An unparsable
/// document is returned unchanged: ingestion then refuses it with its own message.
fn complete_refs(bytes: &[u8], facts: &RunFacts) -> Vec<u8> {
    let Ok(mut document) = serde_json::from_slice::<Value>(bytes) else {
        return bytes.to_vec();
    };
    let mut wanted: Vec<(&str, String)> = Vec::new();
    if let Some(issue) = &facts.issue {
        wanted.push(("issue", issue.clone()));
    }
    if let Some(pr) = facts.pr {
        wanted.push(("pr", pr.to_string()));
    }
    wanted.push(("run", facts.run_id.clone()));
    if let Some(proposals) = document.get_mut("proposals").and_then(Value::as_array_mut) {
        for proposal in proposals {
            let Some(object) = proposal.as_object_mut() else {
                continue;
            };
            let refs = object
                .entry("refs")
                .or_insert_with(|| Value::Array(Vec::new()));
            let Some(list) = refs.as_array_mut() else {
                continue;
            };
            for (kind, id) in &wanted {
                let present = list
                    .iter()
                    .any(|entry| entry["type"] == *kind && entry["id"] == *id);
                if !present {
                    list.push(json!({ "type": kind, "id": id }));
                }
            }
        }
    }
    serde_json::to_vec(&document).unwrap_or_else(|_| bytes.to_vec())
}

fn comparable(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// The registered project of a workspace, else a key made from the folder name of its repository;
/// none when the workspace is no repository (a run worktree whose `.git` is gone).
fn project_for_workspace(projects: &Projects, workspace: &Path) -> Option<ProjectRef> {
    let wanted = comparable(&workspace.to_string_lossy());
    let list = projects.list();
    let found = list
        .iter()
        .find(|project| comparable(&project.path) == wanted)
        .or_else(|| {
            let segment = aidp_core::vault::repo_segment(workspace);
            list.iter()
                .find(|project| aidp_core::vault::repo_segment(Path::new(&project.path)) == segment)
        });
    match found {
        Some(project) => Some(MemoryHub::project_ref(project)),
        None => {
            let anchor = aidp_core::vault::main_worktree_root(workspace);
            anchor.join(GIT_DIR).exists().then(|| ProjectRef {
                key: anchor
                    .file_name()
                    .map_or_else(|| wanted.clone(), |name| name.to_string_lossy().to_string()),
                root: anchor,
            })
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/memory_ingest_tests.rs"]
mod tests;
