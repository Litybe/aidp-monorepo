use aidp_core::models::enums::KnowledgeRoute;

aidp_util::string_enum! {
    /// The kind of work a memory or a context block is for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum Route ("route", crate::error::MemoryError) {
        Code = "code",
        Art = "art",
        Map = "map",
        Doc = "doc",
        Tooling = "tooling",
    }
}

impl Route {
    /// The route memories are filed under for a knowledge route; none for audio.
    pub fn of(route: KnowledgeRoute) -> Option<Self> {
        match route {
            aidp_core::models::enums::KnowledgeRoute::Code => Some(Route::Code),
            aidp_core::models::enums::KnowledgeRoute::Art => Some(Route::Art),
            aidp_core::models::enums::KnowledgeRoute::Map => Some(Route::Map),
            aidp_core::models::enums::KnowledgeRoute::Doc => Some(Route::Doc),
            aidp_core::models::enums::KnowledgeRoute::Tooling => Some(Route::Tooling),
            aidp_core::models::enums::KnowledgeRoute::Audio => None,
        }
    }

    /// Sources worth searching for this route.
    pub fn sources(self) -> &'static [crate::models::enums::source::Source] {
        use crate::models::enums::source::Source;
        match self {
            Route::Code => &[Source::Code, Source::Doc, Source::Knowledge, Source::Bible],
            Route::Art => &[Source::Bible, Source::Doc, Source::Knowledge],
            Route::Map => &[Source::Bible, Source::Doc, Source::Knowledge, Source::Code],
            Route::Doc => &[Source::Bible, Source::Doc, Source::Knowledge],
            Route::Tooling => &[Source::Knowledge, Source::Doc],
        }
    }

    /// Domains an agent without a specific role reads for this route.
    pub fn domains(self) -> &'static [crate::models::enums::domain::Domain] {
        use crate::models::enums::domain::Domain;
        match self {
            Route::Code => &[
                Domain::Unity,
                Domain::Csharp,
                Domain::Mechanics,
                Domain::GameDesign,
            ],
            Route::Art => &[
                Domain::PixelArt,
                Domain::PixelAnimation,
                Domain::Tooling,
                Domain::GameDesign,
            ],
            Route::Map => &[
                Domain::LevelDesign,
                Domain::Rooms,
                Domain::Mechanics,
                Domain::Tooling,
                Domain::GameDesign,
            ],
            Route::Doc => &[
                Domain::GameDesign,
                Domain::Lore,
                Domain::Mechanics,
                Domain::Rooms,
            ],
            Route::Tooling => &[Domain::Tooling],
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/route_tests.rs"]
mod tests;
