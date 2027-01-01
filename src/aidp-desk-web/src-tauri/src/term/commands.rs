use super::child_env::child_env;
use super::dim::DEFAULT_SIZE;
use super::frame::Frame;
use super::inst::Inst;
use super::opened::Opened;
use super::select_kind::SelectKind;
use super::select_phase::SelectPhase;
use super::terms::Terms;
use super::{keys, remote};
use crate::desk_error::DeskError;
use crate::DeskConfig;
use serde_json::Value;
use std::collections::HashMap;
use tauri::ipc::Channel;
use tauri::State;

fn default_shell() -> (String, Vec<String>) {
    if cfg!(windows) {
        ("powershell.exe".into(), vec!["-NoLogo".into()])
    } else {
        (
            std::env::var("SHELL").unwrap_or_else(|_| "sh".into()),
            vec![],
        )
    }
}

/// Local shell (the default one: the webview cannot choose a program); `cwd` optional.
#[tauri::command]
pub fn term_open_local(
    window: tauri::WebviewWindow,
    terms: State<'_, Terms>,
    on_frame: Channel<Frame>,
    cwd: Option<String>,
) -> Result<u32, DeskError> {
    let (p, a) = default_shell();
    let inst = Inst::new_local(&cwd.unwrap_or_default(), p, a)?;
    Ok(terms.add(inst, on_frame, window.label()))
}

/// `POST /terminals` with `body` (cols/rows/env filled in when missing), then follows the new PTY.
#[tauri::command]
pub async fn term_open_remote(
    window: tauri::WebviewWindow,
    terms: State<'_, Terms>,
    config: State<'_, DeskConfig>,
    on_frame: Channel<Frame>,
    mut body: Value,
    token: Option<String>,
) -> Result<Opened, DeskError> {
    let api = remote::Api::new(config.url.clone(), token);
    if let Some(o) = body.as_object_mut() {
        o.entry("cols").or_insert(DEFAULT_SIZE.0.into());
        o.entry("rows").or_insert(DEFAULT_SIZE.1.into());
        o.entry("env")
            .or_insert_with(|| serde_json::to_value(child_env(HashMap::new())).unwrap_or_default());
    }
    let remote = tauri::async_runtime::spawn_blocking({
        let api = api.clone();
        move || api.call("POST", "/terminals", Some(&body))
    })
    .await??;
    let rid = remote["id"]
        .as_str()
        .ok_or(DeskError::MissingId)?
        .to_string();
    let id = terms.add(Inst::new_remote(api, rid), on_frame, window.label());
    Ok(Opened { id, remote })
}

#[tauri::command]
pub fn term_attach_remote(
    window: tauri::WebviewWindow,
    terms: State<'_, Terms>,
    config: State<'_, DeskConfig>,
    on_frame: Channel<Frame>,
    remote_id: String,
    token: Option<String>,
) -> u32 {
    terms.add(
        Inst::new_remote(remote::Api::new(config.url.clone(), token), remote_id),
        on_frame,
        window.label(),
    )
}

/// Page (re)load: the calling window forgets terminals its previous page left behind. Daemon terminals keep running.
#[tauri::command]
pub fn term_close_all(window: tauri::WebviewWindow, terms: State<'_, Terms>) {
    terms.close_owned(window.label());
}

#[tauri::command]
pub async fn term_input(
    terms: State<'_, Terms>,
    id: u32,
    data: Option<String>,
    key: Option<keys::KeyEv>,
) -> Result<bool, DeskError> {
    Ok(terms.get(id)?.input(data, key))
}

#[tauri::command]
pub async fn term_paste(terms: State<'_, Terms>, id: u32, text: String) -> Result<(), DeskError> {
    terms.get(id)?.paste(&text);
    Ok(())
}

#[tauri::command]
pub async fn term_resize(
    terms: State<'_, Terms>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), DeskError> {
    terms.get(id)?.resize(cols, rows);
    Ok(())
}

/// `delta` > 0 scrolls towards older lines.
#[tauri::command]
pub async fn term_scroll(terms: State<'_, Terms>, id: u32, delta: i32) -> Result<(), DeskError> {
    terms.get(id)?.scroll(delta);
    Ok(())
}

/// `phase`: start | update | clear; `kind` (start): simple | semantic | lines.
#[tauri::command]
pub async fn term_select(
    terms: State<'_, Terms>,
    id: u32,
    phase: SelectPhase,
    row: usize,
    col: usize,
    right: bool,
    kind: Option<SelectKind>,
) -> Result<(), DeskError> {
    terms
        .get(id)?
        .select(phase, row, col, right, kind.unwrap_or(SelectKind::Simple));
    Ok(())
}

#[tauri::command]
pub async fn term_copy(terms: State<'_, Terms>, id: u32) -> Result<Option<String>, DeskError> {
    Ok(terms.get(id)?.term.lock().selection_to_string())
}

/// Forgets the terminal; `kill` also ends a remote one on the daemon (else it keeps running).
#[tauri::command]
pub async fn term_close(terms: State<'_, Terms>, id: u32, kill: bool) -> Result<(), DeskError> {
    if let Some(inst) = terms.remove(id) {
        inst.shutdown();
        if let (true, Some((rid, api))) = (kill, inst.remote.clone()) {
            tauri::async_runtime::spawn_blocking(move || {
                api.call("DELETE", &format!("/terminals/{rid}"), None)
            })
            .await??;
        }
    }
    Ok(())
}
