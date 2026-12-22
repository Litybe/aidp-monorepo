//! One JSON document owned by a store: serialized atomic writes that never replace an unreadable file.

use crate::store::{ensure_writable, read_json_checked, write_json};
use crate::sync::lock;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::marker::PhantomData;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct JsonStore<T> {
    file: PathBuf,
    writer: Mutex<()>,
    document: PhantomData<fn() -> T>,
}

impl<T: Default + Serialize + DeserializeOwned> JsonStore<T> {
    pub fn new(file: PathBuf) -> Self {
        JsonStore {
            file,
            writer: Mutex::new(()),
            document: PhantomData,
        }
    }

    /// The document; a missing or unreadable file reads as empty.
    pub fn read(&self) -> T {
        read_json_checked(&self.file)
            .unwrap_or_else(|error| {
                tracing::warn!(error = %error, file = %self.file.display(), "unreadable document ignored");
                None
            })
            .unwrap_or_default()
    }

    /// Applies `change` and saves the document when it differs; refuses to touch an unreadable file.
    pub fn update<R>(&self, change: impl FnOnce(&mut T) -> R) -> anyhow::Result<R> {
        let _guard = lock(&self.writer);
        let loaded = read_json_checked::<T>(&self.file);
        ensure_writable(&self.file, loaded.as_ref().err().map(String::as_str))?;
        let mut document = loaded.ok().flatten().unwrap_or_default();
        let before = serde_json::to_string(&document)?;
        let outcome = change(&mut document);
        if serde_json::to_string(&document)? != before {
            write_json(&self.file, &document)?;
        }
        Ok(outcome)
    }
}

#[cfg(test)]
#[path = "../tests/unit/json_store_tests.rs"]
mod tests;
