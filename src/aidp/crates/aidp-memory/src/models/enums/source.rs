aidp_util::string_enum! {
    /// A family of indexed documents.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum Source ("source", crate::error::MemoryError) {
        Bible = "bible",
        Doc = "doc",
        Code = "code",
        Ticket = "ticket",
        Knowledge = "knowledge",
        Memory = "memory",
    }
}

use crate::models::constants::limits::RETIRED_RUN_SOURCE;

impl Source {
    /// Sources indexed from files, the default of `rag index`.
    pub const FILE_SOURCES: &'static [Source] = &[
        Source::Bible,
        Source::Doc,
        Source::Code,
        Source::Ticket,
        Source::Knowledge,
    ];

    /// Parses a comma-separated list such as `bible,doc`. The retired `run` source is dropped with
    /// a warning, so a list made only of it is empty and searches every source.
    pub fn parse_list(raw: &str) -> crate::error::Result<Vec<Source>> {
        raw.split(',')
            .filter(|part| !part.trim().is_empty())
            .filter(|part| {
                let retired = part.trim().eq_ignore_ascii_case(RETIRED_RUN_SOURCE);
                if retired {
                    tracing::warn!(
                        "source `{RETIRED_RUN_SOURCE}` is no longer indexed and is ignored"
                    );
                }
                !retired
            })
            .map(Source::parse)
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/source_tests.rs"]
mod tests;
