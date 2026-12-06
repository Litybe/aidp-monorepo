# aidp-desk

Native desktop front (eframe/egui 0.31, glow) for the aidp daemon. Replaces `src/aidp-studio` on the PC.
Standalone crate (own `[workspace]`), not part of `src/aidp`. UI in French, dark only.
No async runtime: blocking `ureq` on 2 workers + 1 SSE thread; results via mpsc then `request_repaint`.
Reactive repaint only: no animation, no polling (freshness = SSE invalidation).

## Architecture (`src/`)
- `api/client.rs` Bearer client, `ApiError` (unreachable | http{status,code,message,errors} | parse), 401 -> login.
- `api/jobs.rs` 2-worker pool, `request(key, call)`; `api/keys.rs` query keys (`a/b`, prefix = segment prefix);
  `api/types/` serde mirrors (`#[serde(default)]`, unknown fields ignored).
- `store.rs` query cache: `get::<T>(key, path)` -> `Query{data,state,error,fetching}`; dedup; `invalidate(prefix)` is lazy.
- `realtime.rs` SSE (`/events`, backoff 1-30 s, gap/restart -> invalidate all, invalidation `RULES`), `Streams`/`SessionStream` (ring 300, 600 chars).
- `actions.rs` POST/PUT/PATCH state per id + targeted refresh; `ui/` widgets (`toasts`, `images` LRU by bytes).
- `theme.rs` tokens; `format.rs` fr-FR; `nav.rs`; `shortcuts.rs` (Ctrl+K, `/`, chord `g`+h/b/i/u/a/m/$/s); `shell.rs`; `app.rs`; `cx.rs`.
- `pages/` one module per page, registered once in `pages/mod.rs`.

## Add to a page
Edit only your file(s) in `pages/`. Keep `pub struct XPage` + `fn ui(&mut self, ui, cx: &mut Cx)`; put state in the struct.
```rust
let q = cx.get::<List<Ticket>>(keys::TICKET_LIST, "/tickets");        // cached, fetched once
if ui::query_ui(ui, &q, |ui, t| { /* draw t.0 */ }) { cx.store.retry(keys::TICKET_LIST); }
cx.view::<Foo>(ui, "foo/x", "/foo", |ui, foo| { /* loading+error handled */ });
cx.action_button(ui, "launch:K-1", "Lancer", "/tickets/K-1/launch", None, Some("Lancé")); // pending/✓/toast
```
New query key: add a const/fn in `api/keys.rs` under the prefix SSE invalidates (see `RULES` in `realtime.rs`).
New type: `api/types/`. Need a new nav entry: `nav.rs` + `pages/mod.rs`.

## `Cx` cheat-sheet
`ctx`, `store`, `actions`, `toasts`, `nav`, `images`, `streams`, `client`, `realtime`, `project`, `theme`.
`get`, `view`, `invalidate(prefix)`, `post/put/patch(id, path, body, ok_msg)`, `action_state(id)`, `action_button`,
`go(Route)`, `open_issue(key)`, `back()`, `toast/toast_ok/toast_err`, `session_stream(id)`, `phase()`.
Widgets (`ui::`): `Tone`, `pill`, `card`, `muted`, `page_title`, `confirm_button`, `action_button`, `tab_bar`,
`virtual_list`, `query_ui`, `modal`. `images.get(path)` -> lazy texture. `format::{int,number,usd,tokens,bytes,duration,relative,datetime}`.
Shell: `cx.open_run_dialog()` (« Nouveau run »), `cx.open_ticket_run_dialog(key)` (« Lancer un run… »), `cx.logout()`,
`cx.connect(url, token, remember)`. Palette: Ctrl+K, `/`, `?` (`palette.rs`); pure logic in `palette.rs` / `forms.rs`.
Prefs: `cx.prefs()` -> `config::Prefs`, a string key/value section of `aidp-desk.json` (max 64 keys, 4 KB each):
```rust
let v = cx.prefs().get("board/filter");            // Option<&str>;  cx.prefs().parse::<bool>("k")
cx.prefs().set("board/filter", "bug");             // no-op if unchanged; saved once, 800 ms after the last change
```
Rules: never block the UI thread (no `client.get` in `ui`); no `request_repaint` loops; bounded buffers only.

## Run / build
```
cargo run -- --url http://127.0.0.1:3001 [--token T]     # config: $AIDP_DESK_DIR/aidp-desk.json, else next to the exe
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cargo build --release                                       # opt-level s, fat LTO, strip
```
Keep `CARGO_TARGET_DIR` on D:. Sessions page (embedded terminal): add `egui_term = "0.1"` (needs egui ^0.31, already pinned).

## Self-check
`AIDP_DESK_DIR=<scratch> AIDP_DESK_SHOTS=<dir> cargo run --release -- --url http://127.0.0.1:3001` visits every page at 1400x900,
saves one PNG per view, then exits. Read-only: the client refuses POST/PUT/PATCH in this mode.
