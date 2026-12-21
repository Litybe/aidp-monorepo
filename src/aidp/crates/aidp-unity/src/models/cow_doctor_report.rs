use crate::models::enums::CowInterlockStatus;
use crate::models::{CowGoldenMeta, CowProbeReport};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Diagnostic report for Unity copy-on-write readiness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CowDoctorReport {
    pub ok: bool,
    pub project: PathBuf,
    pub is_unity_project: bool,
    pub golden_root: PathBuf,
    pub golden_exists: bool,
    pub golden_meta: Option<CowGoldenMeta>,
    pub interlock: CowInterlockStatus,
    pub foreign_build_state: Vec<String>,
    pub probe: CowProbeReport,
    pub max_refcount: Option<u64>,
    pub refs_headroom: u64,
}
