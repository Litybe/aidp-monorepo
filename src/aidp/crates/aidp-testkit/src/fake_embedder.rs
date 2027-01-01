//! An embedder that answers the same vector for every text.

use aidp_memory::{embedder::Embedder, error::Result};

/// The model id every [`FakeEmbedder`] answers.
pub const FAKE_MODEL: &str = "fake-model";

/// Embeds every text as `dim` ones.
pub struct FakeEmbedder {
    pub dim: usize,
}

impl Embedder for FakeEmbedder {
    fn model_id(&self) -> &str {
        FAKE_MODEL
    }

    fn dim(&self) -> usize {
        self.dim
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|_| vec![1.0; self.dim]).collect())
    }
}

#[cfg(test)]
#[path = "../tests/unit/fake_embedder_tests.rs"]
mod tests;
