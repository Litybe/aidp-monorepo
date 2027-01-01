use super::memory_knowledge;
use crate::args::memory::{MemoryOp, ProjectArg, RagOp};
use crate::ctx::Ctx;
use crate::models::command_output::CommandOutput;
use crate::models::memory_add_args::MemoryAddArgs;
use crate::models::memory_context_args::MemoryContextArgs;
use crate::models::memory_edit_args::MemoryEditArgs;
use crate::models::rag_search_args::RagSearchArgs;
use aidp_core::{models::enums::exit_status::ExitStatus, Format};
use aidp_memory::agent_roles::{narrow_by_route, parse_domains, role_of};
use aidp_memory::embedder::Embedder;
use aidp_memory::embedding_index::{embed_pending, lacks_vectors};
use aidp_memory::glossary;
use aidp_memory::models::constants::code_graph::{DEFAULT_DEPTH, DEFAULT_LIMIT};
use aidp_memory::models::constants::paths::NOTES_DIR;
use aidp_memory::models::constants::remote::{EMBED_READ_TIMEOUT_SECS, HOOK_EMBED_TIMEOUT_MS};
use aidp_memory::models::enums::gc_mode::GcMode;
use aidp_memory::models::hit_view::HitView;
use aidp_memory::models::memory_filter::MemoryFilter;
use aidp_memory::models::memory_patch::MemoryPatch;
use aidp_memory::models::memory_ref::MemoryRef;
use aidp_memory::roots;
use aidp_memory::{
    code_graph::format_skeleton,
    error::MemoryError,
    indexer::Indexer,
    manager::MemoryManager,
    models::{
        context_request::ContextRequest,
        enums::{
            graph_action::GraphAction, memory_kind::MemoryKind, memory_status::MemoryStatus,
            ref_type::RefType, route::Route, source::Source,
        },
        graph_query::GraphQuery,
        index_options::IndexOptions,
        index_root::IndexRoot,
        memory::Memory,
        new_memory::NewMemory,
        project_ref::ProjectRef,
        search_query::SearchQuery,
    },
    pack::{pack, render_markdown},
    project::{is_registered, resolve_project},
    remote_embedder::{quiet_remote_embedder, remote_embedder},
    retriever::Retriever,
    retriever_factory::build_retriever,
    store::MemoryStore,
};
use aidp_tickets::store::TicketStore;
use aidp_util::names::KNOWLEDGE_DIR;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

const NO_RESULT: &str = "Aucun resultat.";
const NO_MEMORY: &str = "Aucune memoire.";
const MODEL_REQUIRED: &str =
    "--embed needs the embedding model running in the daemon; start it with `aidp memory model start` (see `aidp memory model status`)";
const ISSUE_NOT_MIRRORED: &str = "issue not found in the ticket mirror; searching without its text";

pub(super) struct Opened {
    pub(super) store: MemoryStore,
    pub(super) project: ProjectRef,
    pub(super) known_root: bool,
    /// Opened on the first issue read, then kept for the whole command.
    tickets: OnceCell<Option<TicketStore>>,
}

/// Runs one `aidp rag` verb.
pub fn run_rag(ctx: &Ctx, op: RagOp) -> anyhow::Result<CommandOutput> {
    match op {
        RagOp::Index {
            project,
            source,
            full,
            embed,
        } => rag_index(ctx, project, source, full, embed),
        RagOp::Search {
            query,
            project,
            source,
            path,
            k,
            budget,
            lexical,
            domains,
            agent_type,
        } => rag_search(
            ctx,
            RagSearchArgs {
                query,
                project,
                source,
                path,
                k,
                budget,
                lexical,
                domains,
                agent_type,
            },
        ),
        RagOp::Eval {
            cases,
            project,
            k,
            lexical,
        } => rag_eval(ctx, cases, project, k, lexical),
        RagOp::ImportScip { project, path } => rag_import_scip(ctx, project, path),
        RagOp::Graph {
            project,
            action,
            symbol,
            target,
            depth,
            limit,
        } => rag_graph(ctx, project, action, symbol, target, depth, limit),
        RagOp::Purge { key } => rag_purge(key),
    }
}

fn rag_index(
    ctx: &Ctx,
    project: ProjectArg,
    source: Option<String>,
    full: bool,
    embed: bool,
) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, true)?;
    let options = IndexOptions {
        sources: parse_sources(source.as_deref())?,
        full,
        extra_roots: extra_roots(ctx, &opened.project),
        global_knowledge: global_knowledge_root(ctx),
    };
    let embedder = remote_embedder();
    if embed && embedder.is_none() {
        return Err(MemoryError::Invalid(MODEL_REQUIRED.to_string()).into());
    }
    let mut indexer = Indexer::new(&opened.store);
    if let Some(embedder) = embedder.as_deref() {
        indexer = indexer.with_embedder(embedder);
    }
    let report = indexer.index(&opened.project, &options)?;
    Ok(CommandOutput::json(
        Some(Format::JsonCompact),
        serde_json::to_value(report)?,
    ))
}

fn rag_search(ctx: &Ctx, args: RagSearchArgs) -> anyhow::Result<CommandOutput> {
    let RagSearchArgs {
        query,
        project,
        source,
        path,
        k,
        budget,
        lexical,
        domains,
        agent_type,
    } = args;
    let opened = open(ctx, &project, false)?;
    let retriever = retriever(&opened, lexical);
    let mut request = SearchQuery::new(opened.project.key.clone(), query);
    request.sources = parse_sources(source.as_deref())?;
    request.path_glob = path;
    request.k = k;
    request.domains = parse_domains(&domains, agent_type.as_deref())?;
    request.agent_type = agent_type;
    let packed = pack(retriever.search(&request)?, budget);
    if wants_json(ctx) {
        let views: Vec<HitView> = packed.hits.iter().map(HitView::from).collect();
        return Ok(CommandOutput::json(
            ctx.format(),
            serde_json::to_value(views)?,
        ));
    }
    if packed.hits.is_empty() {
        return Ok(CommandOutput::text(NO_RESULT));
    }
    Ok(CommandOutput::text(render_markdown(&packed).trim_end()))
}

fn rag_eval(
    ctx: &Ctx,
    cases: PathBuf,
    project: ProjectArg,
    k: usize,
    lexical: bool,
) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let content = aidp_util::text::read_text_file(ctx.absolute(&cases))?;
    let mut parsed = aidp_memory::eval::parse_cases(&content)?;
    for case in &mut parsed {
        if let Some(text) = case
            .issue
            .as_deref()
            .and_then(|issue| issue_text(ctx, &opened, issue))
        {
            case.query = format!("{text} {}", case.query);
        }
        case.issue_route = case
            .issue
            .as_deref()
            .and_then(|issue| issue_route(ctx, &opened, issue));
    }
    let manager = MemoryManager::new(&opened.store);
    let report = aidp_memory::eval::evaluate(
        &manager,
        retriever(&opened, lexical).as_ref(),
        &opened.project.key,
        &parsed,
        k,
    )?;
    Ok(CommandOutput::json(
        ctx.format(),
        serde_json::to_value(report)?,
    ))
}

fn rag_import_scip(ctx: &Ctx, project: ProjectArg, path: PathBuf) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, true)?;
    let report = aidp_memory::code_graph::import_scip(
        &opened.store,
        &opened.project.key,
        &ctx.absolute(&path),
    )?;
    if wants_json(ctx) {
        return Ok(CommandOutput::json(
            ctx.format(),
            serde_json::to_value(report)?,
        ));
    }
    Ok(CommandOutput::text(format!(
        "{}: {} symbole(s), {} lien(s), {} fichier(s)",
        report.source_kind, report.nodes, report.edges, report.files
    )))
}

fn rag_graph(
    ctx: &Ctx,
    project: ProjectArg,
    action: String,
    symbol: String,
    target: Option<String>,
    depth: Option<usize>,
    limit: Option<usize>,
) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let request = GraphQuery {
        project: opened.project.key.clone(),
        action: GraphAction::parse(&action)?,
        symbol,
        target,
        depth: depth.unwrap_or(DEFAULT_DEPTH),
        limit: limit.unwrap_or(DEFAULT_LIMIT),
    };
    let result = aidp_memory::code_graph::query(&opened.store, &request)?;
    if wants_json(ctx) {
        return Ok(CommandOutput::json(
            ctx.format(),
            serde_json::to_value(result)?,
        ));
    }
    Ok(CommandOutput::text(format_skeleton(&result).trim_end()))
}

fn rag_purge(key: String) -> anyhow::Result<CommandOutput> {
    let gateway = aidp_gateway_base::paths::state_dir()?;
    if is_registered(&key, Some(&gateway))? {
        return Err(MemoryError::Conflict(format!(
            "`{key}` is a registered project; its index is not purged"
        ))
        .into());
    }
    let report = MemoryStore::open_in(&gateway)?.purge_index(&key)?;
    Ok(CommandOutput::json(
        Some(Format::JsonCompact),
        serde_json::to_value(report)?,
    ))
}

/// Runs one `aidp memory` verb and keeps the vault notes in step with the database.
pub fn run_memory(ctx: &Ctx, op: MemoryOp) -> anyhow::Result<CommandOutput> {
    let read_notes_first = matches!(op, MemoryOp::Context { .. } | MemoryOp::Recall { .. });
    let synced = synced_project(&op);
    if let Some(project) = synced.as_ref().filter(|_| read_notes_first) {
        sync_notes_quietly(ctx, project);
    }
    let output = dispatch_memory(ctx, op)?;
    if let Some(project) = synced.as_ref().filter(|_| !read_notes_first) {
        sync_notes_quietly(ctx, project);
    }
    Ok(output)
}

fn synced_project(op: &MemoryOp) -> Option<ProjectArg> {
    match op {
        MemoryOp::Context { project, .. }
        | MemoryOp::Recall { project, .. }
        | MemoryOp::Add { project, .. }
        | MemoryOp::Edit { project, .. }
        | MemoryOp::Approve { project, .. }
        | MemoryOp::Archive { project, .. }
        | MemoryOp::Merge { project, .. }
        | MemoryOp::Distill { project, .. }
        | MemoryOp::Ingest { project, .. } => Some(project.clone()),
        MemoryOp::Gc {
            project, dry_run, ..
        } if !*dry_run => Some(project.clone()),
        MemoryOp::Gc { .. }
        | MemoryOp::IngestKnowledge { .. }
        | MemoryOp::Inbox { .. }
        | MemoryOp::List { .. }
        | MemoryOp::Show { .. }
        | MemoryOp::Sync { .. }
        | MemoryOp::Model { .. }
        | MemoryOp::Prune { .. }
        | MemoryOp::Hook { .. } => None,
    }
}

pub(super) fn knowledge_dir(ctx: &Ctx, opened: &Opened) -> Option<PathBuf> {
    let vault = ctx.vault_override()?;
    Some(vault.knowledge_dir(&opened.project.key))
}

fn notes_dir(ctx: &Ctx, opened: &Opened) -> Option<PathBuf> {
    Some(knowledge_dir(ctx, opened)?.join(NOTES_DIR))
}

fn sync_notes_quietly(ctx: &Ctx, project: &ProjectArg) {
    let outcome = open(ctx, project, false).and_then(|opened| {
        if let Some(dir) = notes_dir(ctx, &opened) {
            let report = MemoryManager::new(&opened.store).sync_vault(&opened.project.key, &dir)?;
            for rejection in report.rejected {
                tracing::warn!(file = %rejection.file, "memory note refused: {}", rejection.reason);
            }
        }
        embed_memories(&opened)
    });
    if let Err(error) = outcome {
        tracing::warn!(%error, "memory notes not synchronised");
    }
}

fn embed_memories(opened: &Opened) -> anyhow::Result<()> {
    let key = opened.project.key.as_str();
    if !lacks_vectors(&opened.store, key, Source::Memory)? {
        return Ok(());
    }
    let patience = Duration::from_secs(EMBED_READ_TIMEOUT_SECS);
    if let Some(embedder) = quiet_remote_embedder(patience) {
        embed_pending(&opened.store, embedder.as_ref(), key, Some(Source::Memory))?;
    }
    Ok(())
}

fn dispatch_memory(ctx: &Ctx, op: MemoryOp) -> anyhow::Result<CommandOutput> {
    match op {
        MemoryOp::Hook { event } => Ok(super::memory_hook::run(ctx, event)),
        MemoryOp::IngestKnowledge { path, project } => {
            memory_knowledge::ingest_knowledge(ctx, &path, &project)
        }
        MemoryOp::Inbox { op } => memory_knowledge::inbox(ctx, op),
        MemoryOp::Recall {
            query,
            project,
            route,
            budget,
            lexical,
        } => memory_recall(ctx, query, project, route, budget, lexical),
        MemoryOp::Distill {
            journal,
            session,
            project,
        } => super::memory_hook::distill(ctx, &journal, &session, &project),
        MemoryOp::Model { op } => super::memory_model::run(ctx, op),
        MemoryOp::Sync { project } => memory_sync(ctx, project),
        MemoryOp::Context {
            project,
            issue,
            route,
            stage,
            budget,
            lexical,
            domains,
            agent_type,
        } => memory_context(
            ctx,
            MemoryContextArgs {
                project,
                issue,
                route,
                stage,
                budget,
                lexical,
                domains,
                agent_type,
            },
        ),
        MemoryOp::Add {
            project,
            kind,
            title,
            text,
            route,
            paths,
            tags,
            refs,
            status,
            confidence,
            supersedes,
            force,
        } => memory_add(
            ctx,
            MemoryAddArgs {
                project,
                kind,
                title,
                text,
                route,
                paths,
                tags,
                refs,
                status,
                confidence,
                supersedes,
                force,
            },
        ),
        MemoryOp::List {
            project,
            status,
            kind,
            q,
        } => memory_list(ctx, project, status, kind, q),
        MemoryOp::Show { id, project } => memory_show(ctx, id, project),
        MemoryOp::Edit {
            id,
            project,
            kind,
            title,
            text,
            route,
            paths,
            tags,
            confidence,
        } => memory_edit(
            ctx,
            MemoryEditArgs {
                id,
                project,
                kind,
                title,
                text,
                route,
                paths,
                tags,
                confidence,
            },
        ),
        MemoryOp::Approve { id, project } => memory_approve(ctx, id, project),
        MemoryOp::Archive { id, project } => memory_archive(ctx, id, project),
        MemoryOp::Merge { id, into, project } => memory_merge(ctx, id, into, project),
        MemoryOp::Prune { vacuum } => memory_prune(vacuum),
        MemoryOp::Gc {
            project,
            days,
            kind,
            dry_run,
        } => memory_gc(ctx, project, days, kind, dry_run),
        MemoryOp::Ingest { path, project } => memory_ingest(ctx, path, project),
    }
}

fn memory_recall(
    ctx: &Ctx,
    query: String,
    project: ProjectArg,
    route: Option<String>,
    budget: usize,
    lexical: bool,
) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let mut request = ContextRequest::new(opened.project.key.clone());
    request.issue_text = Some(query);
    request.route = route.as_deref().map(Route::parse).transpose()?;
    request.budget_tokens = budget;
    let block = MemoryManager::new(&opened.store)
        .context(&request, retriever(&opened, lexical).as_ref())?;
    if wants_json(ctx) {
        return Ok(CommandOutput::json(
            ctx.format(),
            serde_json::to_value(&block)?,
        ));
    }
    if block.markdown.trim().is_empty() {
        return Ok(CommandOutput::text(NO_RESULT));
    }
    Ok(CommandOutput::text(block.markdown.trim_end()))
}

fn memory_sync(ctx: &Ctx, project: ProjectArg) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let dir = notes_dir(ctx, &opened)
        .ok_or_else(|| MemoryError::NotFound("no vault: the notes have no folder".to_string()))?;
    let report = MemoryManager::new(&opened.store).sync_vault(&opened.project.key, &dir)?;
    embed_memories(&opened)?;
    let refused = !report.rejected.is_empty();
    let output = CommandOutput::json(Some(Format::JsonCompact), serde_json::to_value(report)?);
    Ok(if refused {
        output.with_exit(ExitStatus::PolicyRefusal)
    } else {
        output
    })
}

fn memory_context(ctx: &Ctx, args: MemoryContextArgs) -> anyhow::Result<CommandOutput> {
    let MemoryContextArgs {
        project,
        issue,
        route,
        stage,
        budget,
        lexical,
        domains,
        agent_type,
    } = args;
    let opened = open(ctx, &project, false)?;
    let mut request = ContextRequest::new(opened.project.key.clone());
    request.route = route.as_deref().map(Route::parse).transpose()?;
    request.stage = stage;
    request.budget_tokens = budget;
    request.domains = parse_domains(&domains, agent_type.as_deref())?;
    request.agent_type = agent_type;
    let mut diagnostics = Vec::new();
    if let Some(issue) = issue {
        match issue_text(ctx, &opened, &issue) {
            Some(text) => request.issue_text = Some(text),
            None => diagnostics.push(format!("{issue}: {ISSUE_NOT_MIRRORED}")),
        }
        if request.route.is_none() {
            request.route = issue_route(ctx, &opened, &issue);
        }
        request.issue = Some(issue);
    }
    if request.route.is_none() {
        request.route = request
            .agent_type
            .as_deref()
            .and_then(role_of)
            .and_then(|role| role.route);
    }
    request.domains = narrow_by_route(
        std::mem::take(&mut request.domains),
        request.agent_type.as_deref(),
        request.route,
    );
    let manager = MemoryManager::new(&opened.store);
    let block = manager.context(&request, retriever(&opened, lexical).as_ref())?;
    let output = if wants_json(ctx) {
        CommandOutput::json(ctx.format(), serde_json::to_value(&block)?)
    } else {
        CommandOutput::text(block.markdown.trim_end())
    };
    Ok(output.with_diagnostics(diagnostics))
}

fn memory_add(ctx: &Ctx, args: MemoryAddArgs) -> anyhow::Result<CommandOutput> {
    let MemoryAddArgs {
        project,
        kind,
        title,
        text,
        route,
        paths,
        tags,
        refs,
        status,
        confidence,
        supersedes,
        force,
    } = args;
    let opened = open(ctx, &project, false)?;
    let mut new = NewMemory::proposal(
        opened.project.key.clone(),
        MemoryKind::parse(&kind)?,
        title,
        text,
    );
    new.status = MemoryStatus::parse(&status)?;
    new.confidence = confidence;
    new.scope.route = route.as_deref().map(Route::parse).transpose()?;
    new.scope.paths = paths;
    new.scope.tags = tags;
    new.refs = refs
        .iter()
        .map(|raw| parse_ref(raw))
        .collect::<Result<_, _>>()?;
    new.supersedes = supersedes;
    let embedder = if force {
        None
    } else {
        quiet_remote_embedder(Duration::from_millis(HOOK_EMBED_TIMEOUT_MS))
    };
    let outcome = MemoryManager::new(&opened.store).add_checked(new, embedder.as_deref())?;
    let json = serde_json::to_value(&outcome)?;
    match &outcome.similar {
        Some(similar) if !wants_json(ctx) => Ok(CommandOutput::text(format!(
            "{} [{}] {}
proche de {similar} : `aidp memory show {similar}` (--force pour ignorer ce controle)",
            outcome.memory.id, outcome.memory.status, outcome.memory.title
        ))),
        _ => memory_output(ctx, &outcome.memory, json),
    }
}

fn memory_list(
    ctx: &Ctx,
    project: ProjectArg,
    status: Option<String>,
    kind: Option<String>,
    q: Option<String>,
) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let filter = MemoryFilter {
        status: status.as_deref().map(MemoryStatus::parse).transpose()?,
        kind: kind.as_deref().map(MemoryKind::parse).transpose()?,
        query: q,
    };
    let memories = MemoryManager::new(&opened.store).list(&opened.project.key, &filter)?;
    list_output(ctx, &memories)
}

fn memory_show(ctx: &Ctx, id: String, project: ProjectArg) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let memory = MemoryManager::new(&opened.store).get(&opened.project.key, &id)?;
    if wants_json(ctx) {
        return Ok(CommandOutput::json(
            ctx.format(),
            serde_json::to_value(&memory)?,
        ));
    }
    Ok(CommandOutput::text(describe(&memory)))
}

fn memory_edit(ctx: &Ctx, args: MemoryEditArgs) -> anyhow::Result<CommandOutput> {
    let MemoryEditArgs {
        id,
        project,
        kind,
        title,
        text,
        route,
        paths,
        tags,
        confidence,
    } = args;
    let opened = open(ctx, &project, false)?;
    let patch = MemoryPatch {
        kind: kind.as_deref().map(MemoryKind::parse).transpose()?,
        title,
        text,
        route: route.as_deref().map(Route::parse).transpose()?,
        paths: (!paths.is_empty()).then_some(paths),
        tags: (!tags.is_empty()).then_some(tags),
        confidence,
    };
    let memory = MemoryManager::new(&opened.store).edit(&opened.project.key, &id, &patch)?;
    single_output(ctx, &memory)
}

fn memory_approve(ctx: &Ctx, id: String, project: ProjectArg) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let memory = MemoryManager::new(&opened.store).approve(&opened.project.key, &id)?;
    single_output(ctx, &memory)
}

fn memory_archive(ctx: &Ctx, id: String, project: ProjectArg) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let memory = MemoryManager::new(&opened.store).archive(&opened.project.key, &id)?;
    single_output(ctx, &memory)
}

fn memory_merge(
    ctx: &Ctx,
    id: String,
    into: String,
    project: ProjectArg,
) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let memory = MemoryManager::new(&opened.store).merge(&opened.project.key, &id, &into)?;
    single_output(ctx, &memory)
}

fn memory_prune(vacuum: bool) -> anyhow::Result<CommandOutput> {
    let gateway = aidp_gateway_base::paths::state_dir()?;
    let report = MemoryStore::open_in(&gateway)?.prune(vacuum)?;
    Ok(CommandOutput::json(
        Some(Format::JsonCompact),
        serde_json::to_value(report)?,
    ))
}

fn memory_gc(
    ctx: &Ctx,
    project: ProjectArg,
    days: Option<i64>,
    kind: Option<String>,
    dry_run: bool,
) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let days = days.unwrap_or_else(|| aidp_core::settings::current().memory.stale_after_days());
    let kind = kind.as_deref().map(MemoryKind::parse).transpose()?;
    let mode = if dry_run {
        GcMode::Preview
    } else {
        GcMode::Apply
    };
    let stale =
        MemoryManager::new(&opened.store).gc_filtered(&opened.project.key, days, kind, mode)?;
    list_output(ctx, &stale)
}

fn memory_ingest(ctx: &Ctx, path: PathBuf, project: ProjectArg) -> anyhow::Result<CommandOutput> {
    let opened = open(ctx, &project, false)?;
    let target = ctx.absolute(&path);
    let route_of = |issue: &str| issue_route(ctx, &opened, issue);
    let report =
        MemoryManager::new(&opened.store).ingest_routed(&opened.project.key, &target, &route_of)?;
    let refused = !report.rejected.is_empty();
    let output = if wants_json(ctx) {
        CommandOutput::json(ctx.format(), serde_json::to_value(&report)?)
    } else {
        let mut lines = vec![format!(
            "{} fichier(s): {} cree(s), {} deja connu(s), {} active(s), {} refuse(s)",
            report.files,
            report.created,
            report.deduplicated,
            report.activated,
            report.rejected.len()
        )];
        lines.extend(
            report
                .rejected
                .iter()
                .map(|entry| format!("- {}: {}", entry.file, entry.reason)),
        );
        CommandOutput::text(lines.join("\n"))
    };
    Ok(if refused {
        output.with_exit(ExitStatus::PolicyRefusal)
    } else {
        output
    })
}

pub(super) fn open(ctx: &Ctx, argument: &ProjectArg, strict: bool) -> anyhow::Result<Opened> {
    open_at(
        ctx,
        &aidp_gateway_base::paths::state_dir()?,
        argument,
        strict,
    )
}

pub(super) fn open_at(
    ctx: &Ctx,
    gateway: &Path,
    argument: &ProjectArg,
    strict: bool,
) -> anyhow::Result<Opened> {
    let workspace = ctx.workspace();
    let resolved = resolve_project(argument.project.as_deref(), Some(gateway), &workspace);
    let (project, known_root) = match resolved {
        Ok(project) => (project, true),
        Err(MemoryError::NotFound(_)) if !strict => match &argument.project {
            Some(key) => (
                ProjectRef {
                    key: key.clone(),
                    root: workspace,
                },
                false,
            ),
            None => return Err(resolved.unwrap_err().into()),
        },
        Err(error) => return Err(error.into()),
    };
    if let Some(vault) = ctx.apply_vault_settings() {
        glossary::install_from_dir(&vault.root.join(KNOWLEDGE_DIR));
    }
    Ok(Opened {
        store: MemoryStore::open_in(gateway)?,
        project,
        known_root,
        tickets: OnceCell::new(),
    })
}

pub(super) fn retriever(opened: &Opened, lexical: bool) -> Box<dyn Retriever + '_> {
    let root = opened.known_root.then(|| opened.project.root.clone());
    let embedder = if lexical { None } else { remote_embedder() };
    build_retriever(&opened.store, root, embedder)
}

/// The daemon's embedder with the hook timeout, `None` when it does not answer at once.
pub(super) fn hook_embedder() -> Option<Box<dyn Embedder>> {
    quiet_remote_embedder(Duration::from_millis(HOOK_EMBED_TIMEOUT_MS))
}

/// Hybrid retrieval through the running daemon, lexical when it does not answer at once; never warns, never waits long.
pub(super) fn hook_retriever(opened: &Opened) -> Box<dyn Retriever + '_> {
    let root = opened.known_root.then(|| opened.project.root.clone());
    build_retriever(&opened.store, root, hook_embedder())
}

pub(super) fn wants_json(ctx: &Ctx) -> bool {
    matches!(
        ctx.format(),
        Some(Format::JsonCompact | Format::JsonPretty | Format::Ndjson)
    )
}

fn parse_sources(raw: Option<&str>) -> Result<Vec<Source>, MemoryError> {
    raw.map_or_else(|| Ok(Vec::new()), Source::parse_list)
}

fn parse_ref(raw: &str) -> Result<MemoryRef, MemoryError> {
    let (kind, id) = raw.split_once(':').ok_or_else(|| {
        MemoryError::Invalid(format!(
            "invalid --ref `{raw}`; expected type:id such as issue:GH-12"
        ))
    })?;
    Ok(MemoryRef {
        ref_type: RefType::parse(kind)?,
        id: id.trim().to_string(),
    })
}

pub(super) fn extra_roots(ctx: &Ctx, project: &ProjectRef) -> Vec<IndexRoot> {
    let Some(vault) = ctx.vault_override() else {
        return Vec::new();
    };
    vec![roots::knowledge_root(&vault.root, &project.key)]
}

/// `<vault>/Knowledge/_global`, indexed under the `_global` project.
pub(super) fn global_knowledge_root(ctx: &Ctx) -> Option<IndexRoot> {
    let vault = ctx.vault_override()?;
    Some(roots::global_knowledge_root(&vault.root))
}

fn ticket_mirror(ctx: &Ctx, opened: &Opened, issue: &str) -> Option<String> {
    let store = opened
        .tickets
        .get_or_init(|| TicketStore::open(&ctx.vault_override()?.root).ok());
    roots::ticket_note(store.as_ref()?, &opened.project.root, issue)
}

fn issue_text(ctx: &Ctx, opened: &Opened, issue: &str) -> Option<String> {
    ticket_mirror(ctx, opened, issue).map(|mirror| aidp_memory::context::issue_query_text(&mirror))
}

fn issue_route(ctx: &Ctx, opened: &Opened, issue: &str) -> Option<Route> {
    ticket_mirror(ctx, opened, issue).and_then(|mirror| aidp_memory::context::ticket_route(&mirror))
}

fn describe(memory: &Memory) -> String {
    let refs = memory
        .refs
        .iter()
        .map(|reference| format!("{}:{}", reference.ref_type, reference.id))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} [{}] ({}) {}\n{}\nconfiance {:.2}, preuves {}, utilisations {}\nroute: {} | chemins: {} | tags: {}\nrefs: {}\ncree {} | modifie {} | utilise {}",
        memory.id,
        memory.status,
        memory.kind,
        memory.title,
        memory.text,
        memory.confidence,
        memory.evidence,
        memory.uses,
        memory.scope.route.map_or("-", |route| route.as_str()),
        memory.scope.paths.join(", "),
        memory.scope.tags.join(", "),
        refs,
        memory.created_at,
        memory.updated_at,
        memory.last_used_at.as_deref().unwrap_or("jamais"),
    )
}

fn memory_output(
    ctx: &Ctx,
    memory: &Memory,
    json: serde_json::Value,
) -> anyhow::Result<CommandOutput> {
    if wants_json(ctx) {
        return Ok(CommandOutput::json(ctx.format(), json));
    }
    Ok(CommandOutput::text(format!(
        "{} [{}] {}",
        memory.id, memory.status, memory.title
    )))
}

fn single_output(ctx: &Ctx, memory: &Memory) -> anyhow::Result<CommandOutput> {
    memory_output(ctx, memory, serde_json::to_value(memory)?)
}

fn list_output(ctx: &Ctx, memories: &[Memory]) -> anyhow::Result<CommandOutput> {
    if wants_json(ctx) {
        return Ok(CommandOutput::json(
            ctx.format(),
            serde_json::to_value(memories)?,
        ));
    }
    if memories.is_empty() {
        return Ok(CommandOutput::text(NO_MEMORY));
    }
    let mut lines = vec![
        "| id | statut | type | preuves | titre |".to_string(),
        "|---|---|---|---|---|".to_string(),
    ];
    lines.extend(memories.iter().map(|memory| {
        format!(
            "| {} | {} | {} | {} | {} |",
            memory.id, memory.status, memory.kind, memory.evidence, memory.title
        )
    }));
    Ok(CommandOutput::text(lines.join("\n")))
}
