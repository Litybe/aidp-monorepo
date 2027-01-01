//! Why a push branch or a transcript's usage was refused.

use std::path::PathBuf;

use aidp_agents::models::enums::agent_error::AgentError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ClaudeError {
    #[error("invalid push branch name: {0:?}")]
    InvalidPushBranch(String),
    #[error("open {}: {error}", .path.display())]
    Open {
        path: PathBuf,
        error: std::io::Error,
    },
    #[error("read {}: {error}", .path.display())]
    ReadDir {
        path: PathBuf,
        error: std::io::Error,
    },
    #[error(
        "agent JSONL not found for session={session_id} agent={agent_id} in {}",
        .projects_dir.display()
    )]
    AgentTranscriptNotFound {
        session_id: String,
        agent_id: String,
        projects_dir: PathBuf,
    },
    #[error("cannot determine the transcripts directory")]
    NoTranscriptsDir,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<ClaudeError> for AgentError {
    fn from(error: ClaudeError) -> Self {
        match error {
            ClaudeError::InvalidPushBranch(_) => Self::InvalidReply(error.to_string()),
            other => Self::Io(std::io::Error::other(other)),
        }
    }
}
