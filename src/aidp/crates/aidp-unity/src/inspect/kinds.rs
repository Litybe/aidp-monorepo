//! Closed vocabularies of the inspection reports, as the API writes them.

use serde::Serialize;

/// Type of an Animator parameter (`m_Type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum AnimatorParamKind {
    Float,
    Int,
    Bool,
    Trigger,
    Unknown,
}

impl AnimatorParamKind {
    pub(super) fn from_code(code: i64) -> Self {
        match code {
            1 => Self::Float,
            3 => Self::Int,
            4 => Self::Bool,
            9 => Self::Trigger,
            _ => Self::Unknown,
        }
    }
}

/// Comparison of a transition condition (`m_ConditionMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum AnimatorMode {
    If,
    IfNot,
    Greater,
    Less,
    Equals,
    NotEquals,
    Unknown,
}

impl AnimatorMode {
    pub(super) fn from_code(code: i64) -> Self {
        match code {
            1 => Self::If,
            2 => Self::IfNot,
            3 => Self::Greater,
            4 => Self::Less,
            6 => Self::Equals,
            7 => Self::NotEquals,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum AnimatorIssueKind {
    OrphanState,
    MissingMotion,
    UnknownParam,
    DeadEndState,
}

/// Type of a ScriptableObject column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ScriptableColumnKind {
    String,
    Number,
    Bool,
    Ref,
    List,
}

/// Type of an editable prefab field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum PrefabFieldKind {
    Number,
    Bool,
    String,
    Vector,
}

/// Shape drawn for a prefab component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum PrefabGizmoKind {
    Sprite,
    Box,
    Circle,
    Capsule,
}

/// Where the reference palette of a scan comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum PaletteMode {
    Custom,
    File,
    Extracted,
}
