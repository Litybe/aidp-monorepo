//! Shared, bounded catalogue access for Rust hosts and the gateway API.

use crate::models::catalog_document::CatalogDocument;
use crate::models::catalog_saved::CatalogSaved;
use crate::models::catalog_template::CatalogTemplate;
use crate::models::catalog_validation::CatalogValidation;
use crate::models::catalog_write_request::CatalogWriteRequest;
use crate::models::constants::catalog::*;
use crate::models::pipeline_catalog::PipelineCatalog;
use aidp_core::domain_error::DomainError;
use aidp_core::settings::current;
use aidp_core::{
    models::pipeline::Pipeline,
    pipeline::{self, MAX_PIPELINE_BYTES},
};
use aidp_flows::{machine::FLOW_LABEL, FlowDef};
use aidp_gateway_base::models::constants::http_status::STATUS_CREATED;
use aidp_gateway_base::models::constants::http_status::STATUS_OK;
use aidp_gateway_base::models::{api_error::ApiError, flow_reply::FlowReply};
use aidp_gateway_base::swr_cache::SwrCache;
use aidp_util::fs::{read_text_capped, ReadCappedError};
use aidp_util::names::TEMPLATES_DIR as TEMPLATES;
use aidp_util::sync::lock;
use serde::Serialize;
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tiny_http::Method;

static WRITE_GUARD: Mutex<()> = Mutex::new(());

type ReadKey = (PathBuf, String);

/// The answers of the catalogue reads, refreshed in the background once stale.
fn read_cache() -> &'static SwrCache<ReadKey, FlowReply> {
    static CACHE: OnceLock<SwrCache<ReadKey, FlowReply>> = OnceLock::new();
    CACHE.get_or_init(|| SwrCache::live(|| current().caches.catalog_ttl()))
}

impl PipelineCatalog {
    pub fn new(skill_root: PathBuf) -> Self {
        Self { root: skill_root }
    }

    fn directory(&self, flows: bool) -> PathBuf {
        let templates = self.root.join(TEMPLATES);
        if flows {
            templates.join(FLOWS)
        } else {
            templates
        }
    }

    fn file(&self, id: &str, flows: bool) -> anyhow::Result<PathBuf> {
        aidp_core::safe_name::check(if flows { FLOW_LABEL } else { TEMPLATE_LABEL }, id)?;
        let directory = self.directory(flows);
        for extension in [YAML_EXTENSION, YML_EXTENSION] {
            let path = directory.join(format!("{id}.{extension}"));
            if path.exists() {
                self.contained(&path)?;
                return Ok(path);
            }
        }
        Err(DomainError::NotFound(id.to_string()).into())
    }

    fn contained(&self, path: &Path) -> anyhow::Result<()> {
        let root = self.root.canonicalize()?;
        if !path.canonicalize()?.starts_with(root) {
            anyhow::bail!("catalogue path escapes the configured skill directory");
        }
        Ok(())
    }

    fn ids(&self, flows: bool) -> anyhow::Result<Vec<String>> {
        let directory = self.directory(flows);
        if !directory.exists() {
            return Ok(Vec::new());
        }
        self.contained(&directory)?;
        let mut ids = Vec::new();
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if !path.is_file()
                || !matches!(
                    path.extension().and_then(|value| value.to_str()),
                    Some(YAML_EXTENSION | YML_EXTENSION)
                )
            {
                continue;
            }
            if let Some(id) = path.file_stem().and_then(|value| value.to_str()) {
                ids.push(id.to_string());
                anyhow::ensure!(ids.len() <= MAX_COLLECTION_FILES, COLLECTION_TOO_LARGE);
            }
        }
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    pub fn templates(&self) -> anyhow::Result<Vec<CatalogTemplate>> {
        collect_bounded(self.ids(false)?, MAX_COLLECTION_BYTES, |id| {
            self.template(id)
        })
    }

    pub fn template(&self, id: &str) -> anyhow::Result<CatalogDocument<CatalogTemplate>> {
        let raw = read_bounded(&self.file(id, false)?)?;
        let pipeline = parse_pipeline(&raw)?;
        anyhow::ensure!(pipeline.id == id, ID_MISMATCH);
        Ok(CatalogDocument {
            parsed: describe(pipeline),
            raw,
        })
    }

    pub fn flows(&self) -> anyhow::Result<Vec<FlowDef>> {
        collect_bounded(self.ids(true)?, MAX_COLLECTION_BYTES, |id| self.flow(id))
    }

    pub fn flow(&self, id: &str) -> anyhow::Result<CatalogDocument<FlowDef>> {
        let raw = read_bounded(&self.file(id, true)?)?;
        let parsed = FlowDef::from_yaml(&raw)?;
        anyhow::ensure!(parsed.id == id, ID_MISMATCH);
        Ok(CatalogDocument { parsed, raw })
    }

    /// Validates before writing; create refuses collisions, update requires an existing template.
    pub fn save_template(
        &self,
        id: &str,
        content: &str,
        create: bool,
    ) -> anyhow::Result<CatalogSaved> {
        aidp_core::safe_name::check(TEMPLATE_LABEL, id)?;
        let pipeline = parse_pipeline(content)?;
        anyhow::ensure!(pipeline.id == id, ID_MISMATCH);
        let _guard = lock(&WRITE_GUARD);
        let directory = self.directory(false);
        fs::create_dir_all(&directory)?;
        self.contained(&directory)?;
        let existing = self.file(id, false);
        let path = if create {
            if existing.is_ok() {
                return Err(DomainError::Conflict(id.to_string()).into());
            }
            if let Err(error) = existing {
                if !error.is::<DomainError>() {
                    return Err(error);
                }
            }
            directory.join(format!("{id}.{YAML_EXTENSION}"))
        } else {
            existing?
        };
        if create {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?
                .write_all(content.as_bytes())?;
        } else {
            aidp_util::fs::write_atomic(&path, content.as_bytes())?;
        }
        Ok(CatalogSaved {
            success: true,
            id: id.to_string(),
        })
    }
}

fn describe(pipeline: Pipeline) -> CatalogTemplate {
    CatalogTemplate {
        input_count: pipeline.inputs.len(),
        stage_count: pipeline.stages.len(),
        pipeline,
        source: "skill".to_string(),
    }
}

fn collect_bounded<T>(
    ids: Vec<String>,
    limit: usize,
    load: impl Fn(&str) -> anyhow::Result<CatalogDocument<T>>,
) -> anyhow::Result<Vec<T>> {
    let mut remaining = limit;
    let mut entries = Vec::new();
    for id in ids {
        let document = load(&id)?;
        remaining = remaining
            .checked_sub(document.raw.len())
            .ok_or_else(|| anyhow::anyhow!(COLLECTION_TOO_LARGE))?;
        entries.push(document.parsed);
    }
    Ok(entries)
}

fn read_bounded(path: &Path) -> anyhow::Result<String> {
    read_text_capped(path, MAX_PIPELINE_BYTES).map_err(|error| match error {
        ReadCappedError::TooLarge => {
            anyhow::anyhow!("catalogue document exceeds the pipeline byte limit")
        }
        ReadCappedError::Io(error) => error.into(),
    })
}

fn parse_pipeline(content: &str) -> anyhow::Result<Pipeline> {
    let pipeline = pipeline::parse(content)?;
    pipeline::topo_sort(&pipeline)?;
    Ok(pipeline)
}

pub fn validate_template(content: &str) -> CatalogValidation {
    match parse_pipeline(content) {
        Ok(_) => CatalogValidation {
            valid: true,
            errors: Vec::new(),
        },
        Err(error) => CatalogValidation {
            valid: false,
            errors: vec![error.to_string()],
        },
    }
}

fn reply<T: Serialize>(status: u16, body: &T) -> anyhow::Result<FlowReply> {
    Ok(FlowReply {
        status,
        body: serde_json::to_value(body)?,
    })
}

fn dispatch(
    catalog: &PipelineCatalog,
    method: &Method,
    segments: &[String],
    body: &Value,
) -> anyhow::Result<Option<FlowReply>> {
    let parts: Vec<&str> = segments.iter().map(String::as_str).collect();
    let document = || {
        serde_json::from_value::<CatalogWriteRequest>(body.clone())
            .map_err(|_| anyhow::anyhow!("content must be a YAML string"))
    };
    let result = match (method, parts.as_slice()) {
        (Method::Get, [TEMPLATES]) => reply(STATUS_OK, &catalog.templates()?),
        (Method::Get, [TEMPLATES, id]) => reply(STATUS_OK, &catalog.template(id)?),
        (Method::Get, [FLOWS]) => reply(STATUS_OK, &catalog.flows()?),
        (Method::Get, [FLOWS, id]) => reply(STATUS_OK, &catalog.flow(id)?),
        (Method::Post, [TEMPLATES, VALIDATE]) => {
            reply(STATUS_OK, &validate_template(&document()?.content))
        }
        (Method::Post, [TEMPLATES]) => {
            let request = document()?;
            let id = request
                .id
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("id is required"))?;
            reply(
                STATUS_CREATED,
                &catalog.save_template(id, &request.content, true)?,
            )
        }
        (Method::Put, [TEMPLATES, id]) => {
            let request = document()?;
            if let Some(body_id) = request.id.as_deref() {
                anyhow::ensure!(body_id == *id, ID_MISMATCH);
            }
            reply(
                STATUS_OK,
                &catalog.save_template(id, &request.content, false)?,
            )
        }
        _ => return Ok(None),
    };
    result.map(Some)
}

/// Catalogue routes use the host HTTP access gate before calling this handler.
pub fn handle(
    skill_root: Option<PathBuf>,
    method: &Method,
    path: &str,
    body: &Value,
) -> Option<FlowReply> {
    let suffix = path.strip_prefix(CATALOG_PREFIX)?;
    if !suffix.starts_with('/') {
        return None;
    }
    let segments = aidp_gateway_base::path_segments::split(suffix.trim_matches('/'));
    let cacheable = *method == Method::Get
        && matches!(
            segments
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice(),
            [TEMPLATES] | [TEMPLATES, _] | [FLOWS] | [FLOWS, _]
        );
    let result = skill_root
        .ok_or_else(|| {
            DomainError::Config("catalogue unavailable: configure AIDP_SKILL_ROOT".to_string())
                .into()
        })
        .and_then(|root| {
            if !cacheable {
                let answer = dispatch(&PipelineCatalog::new(root), method, &segments, body);
                if *method != Method::Get {
                    read_cache().clear();
                }
                return answer;
            }
            let key = (root.clone(), suffix.to_string());
            let missing = suffix.to_string();
            read_cache()
                .get(key, move || {
                    dispatch(
                        &PipelineCatalog::new(root),
                        &Method::Get,
                        &segments,
                        &Value::Null,
                    )?
                    .ok_or_else(|| DomainError::NotFound(missing).into())
                })
                .map(Some)
        });
    match result {
        Ok(reply) => reply,
        Err(error) => Some(ApiError::from(&error).into()),
    }
}

#[cfg(test)]
#[path = "../tests/unit/catalog_tests.rs"]
mod tests;
