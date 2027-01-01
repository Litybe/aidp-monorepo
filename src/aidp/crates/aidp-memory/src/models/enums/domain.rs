aidp_util::string_enum! {
    /// The subject of a knowledge note.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
    pub enum Domain ("domain", crate::error::MemoryError) {
        GameDesign = "game-design",
        Lore = "lore",
        Mechanics = "mechanics",
        Rooms = "rooms",
        Unity = "unity",
        Csharp = "csharp",
        PixelArt = "pixel-art",
        PixelAnimation = "pixel-animation",
        LevelDesign = "level-design",
        Tooling = "tooling",
    }
}
