/// Default of the setting; see `aidp_core::settings`.
pub const MAX_FILE_BYTES: u64 =
    aidp_core::models::constants::settings_memory::DEFAULT_MAX_FILE_BYTES;
/// Characters per token in every budget computation.
pub const CHARS_PER_TOKEN: usize = 4;
/// Longest memory title, in characters.
pub const TITLE_MAX_CHARS: usize = 120;
/// Longest memory text, in characters.
pub const TEXT_MAX_CHARS: usize = 600;
/// Most proposals kept from one `memory-proposals.json`, the most confident first.
pub const MAX_PROPOSALS_PER_FILE: usize = 2;
/// Most active memories a project holds before the automatic activation stops.
pub const MAX_ACTIVE_MEMORIES_PER_PROJECT: usize = 40;
/// Default number of search results.
pub const DEFAULT_K: usize = 20;
/// Default `memory context` budget, in tokens.
pub const DEFAULT_CONTEXT_BUDGET: usize = 2000;
/// Budget of a search over the notes when the caller names none.
pub const DEFAULT_SEARCH_BUDGET: usize = 1500;
/// Share of the context budget the memories may use.
pub const MEMORY_BUDGET_SHARE: f64 = 0.4;
/// Candidates kept before the MMR pass, as a multiple of `k`.
pub const CANDIDATE_FACTOR: usize = 5;
/// Fewest candidates fetched from the index.
pub const MIN_CANDIDATES: usize = 60;
/// Candidates fetched when a path filter is applied after the query.
pub const FILTERED_CANDIDATES: usize = 400;
/// Score multiplier of a chunk reached through the code graph.
pub const GRAPH_DAMPING: f64 = 0.5;
/// Hit chunks used as graph seeds.
pub const GRAPH_SEED_HITS: usize = 8;
/// Neighbours followed per seed symbol.
pub const GRAPH_NEIGHBOURS_PER_SEED: usize = 5;
/// Most chunks added by the graph expansion.
pub const GRAPH_MAX_ADDED: usize = 30;
/// Memories fetched as dedup candidates.
pub const DEDUP_CANDIDATES: usize = 8;
/// Evidence needed for the automatic activation.
pub const AUTO_ACTIVATE_EVIDENCE: u32 = 2;
/// Distinct issues needed for the automatic activation.
pub const AUTO_ACTIVATE_ISSUES: usize = 2;
/// Confidence needed for the automatic activation.
pub const AUTO_ACTIVATE_CONFIDENCE: f64 = 0.8;
/// Confidence from which a memory written by an automatic source is active at once.
pub const AUTO_SOURCE_ACTIVATE_CONFIDENCE: f64 = 0.9;
/// Confidence given to a memory added without one.
pub const DEFAULT_CONFIDENCE: f64 = 0.7;
/// Most active memories considered for one context block.
pub const MAX_CONTEXT_MEMORIES: usize = 30;
/// Most query terms sent to the index.
pub const MAX_QUERY_TERMS: usize = 24;
/// Most identifier tokens kept per chunk.
pub const MAX_IDENT_TOKENS: usize = 400;
/// Shortest term that gets a prefix match.
pub const PREFIX_MIN_CHARS: usize = 3;
/// Terms longer than this lose a trailing plural mark.
pub const PLURAL_MIN_CHARS: usize = 5;
/// Directory depth explored by `memory ingest` under a folder.
pub const INGEST_MAX_DEPTH: usize = 6;
/// Rows deleted per transaction by `memory prune`.
pub const PRUNE_BATCH: usize = 5000;
/// Spelling of the source of run files, no longer indexed and ignored when asked for.
pub const RETIRED_RUN_SOURCE: &str = "run";
