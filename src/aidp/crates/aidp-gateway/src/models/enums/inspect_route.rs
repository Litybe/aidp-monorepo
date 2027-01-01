use crate::models::constants::routes::UNITY_SEGMENT;

/// An inspection route under `/api/unity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectRoute {
    Health,
    Deps,
    Sprites,
    Audio,
    File,
    Prefabs,
    Prefab,
    Anims,
    Anim,
    Animators,
    Animator,
    Scriptables,
    ScriptableTable,
    Scenes,
    Palette,
    Build,
    ProfilerSnapshot,
    PatchPrefab,
    PatchScriptable,
}

impl InspectRoute {
    pub fn parse(segments: &[&str]) -> Option<Self> {
        let [UNITY_SEGMENT, rest @ ..] = segments else {
            return None;
        };
        Some(match rest {
            ["health"] => Self::Health,
            ["deps"] => Self::Deps,
            ["sprites"] => Self::Sprites,
            ["audio"] => Self::Audio,
            ["file"] => Self::File,
            ["prefabs"] => Self::Prefabs,
            ["prefab"] => Self::Prefab,
            ["anims"] => Self::Anims,
            ["anim"] => Self::Anim,
            ["animators"] => Self::Animators,
            ["animator"] => Self::Animator,
            ["scriptables"] => Self::Scriptables,
            ["scriptables", "table"] => Self::ScriptableTable,
            ["scenes"] => Self::Scenes,
            ["palette"] => Self::Palette,
            ["build"] => Self::Build,
            ["profiler", "snapshot"] => Self::ProfilerSnapshot,
            ["prefab", "patch"] => Self::PatchPrefab,
            ["scriptable", "patch"] => Self::PatchScriptable,
            _ => return None,
        })
    }

    /// True for the routes that write; every other one is a `GET`.
    pub fn is_post(self) -> bool {
        matches!(
            self,
            Self::ProfilerSnapshot | Self::PatchPrefab | Self::PatchScriptable
        )
    }
}
