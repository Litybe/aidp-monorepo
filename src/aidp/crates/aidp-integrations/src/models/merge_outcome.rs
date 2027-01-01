//! Result of a merge attempt on a pull request.

use serde::ser::{Serialize, SerializeStruct, Serializer};

const FIELD_COUNT: usize = 6;

/// `rebased`: the branch was behind and was updated first. `Conflict`: the PR conflicts with its
/// base and was not merged; `detail` says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeOutcome {
    Merged {
        rebased: bool,
        sha: Option<String>,
        branch_deleted: bool,
        detail: Vec<String>,
    },
    Conflict {
        detail: Vec<String>,
    },
}

impl MergeOutcome {
    pub fn merged(&self) -> bool {
        matches!(self, Self::Merged { .. })
    }
}

/// The wire form stays flat: `merged`, `conflict`, `rebased`, `sha`, `branchDeleted`, `detail`.
impl Serialize for MergeOutcome {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (rebased, sha, branch_deleted, detail) = match self {
            Self::Merged {
                rebased,
                sha,
                branch_deleted,
                detail,
            } => (*rebased, sha.as_deref(), *branch_deleted, detail),
            Self::Conflict { detail } => (false, None, false, detail),
        };
        let mut wire = serializer.serialize_struct("MergeOutcome", FIELD_COUNT)?;
        wire.serialize_field("merged", &self.merged())?;
        wire.serialize_field("conflict", &!self.merged())?;
        wire.serialize_field("rebased", &rebased)?;
        wire.serialize_field("sha", &sha)?;
        wire.serialize_field("branchDeleted", &branch_deleted)?;
        wire.serialize_field("detail", detail)?;
        wire.end()
    }
}
