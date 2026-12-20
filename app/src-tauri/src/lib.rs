//! Tauri shell: thin IPC commands over msess-core.
//!
//! On launch the library comes from the saved index (instant) or, the first
//! time, a full scan; every command awaits that. A background pass then
//! re-reads only sessions whose files changed, derives missing titles, and
//! caches searchable text, each step a few sessions at a time. The same
//! cheap pass reruns when the window regains focus. Blocking work runs on the
//! blocking pool so the UI thread never stalls.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use msess_core::{
    AgentInfo, AnnotationPatch, FitOptions, TargetModel, TransferEstimate, ContentHit, DeleteRequest, DeleteResult, Error, Library, MessageItem, Page,
    ProjectInfo, SessionDetail, SessionQuery, SessionSummary, TagInfo, TransferRequest, TransferResult, launch,
    storage,
};
use serde::{Deserialize, Serialize};
use msess_core::titles::{self, TitleCache};
use msess_core::{agents as sources, index};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::OnceCell;

type Shared = Arc<RwLock<Library>>;
type CmdResult<T> = Result<T, Error>;

#[derive(Default)]
struct AppState {
    library: OnceCell<Shared>,
    settings_path: RwLock<Option<PathBuf>>,
    /// One background pass at a time; when the last one started.
    background: Arc<Mutex<Option<Instant>>>,
}

impl AppState {
    async fn lib(&self) -> CmdResult<Shared> {
        self.library
            .get_or_try_init(|| async {
                tauri::async_runtime::spawn_blocking(|| {
                    // The saved list when there is one; the background pass
                    // brings it up to date. Otherwise scan everything once.
                    let lib = Library::load_cached().unwrap_or_else(|| {
                        let lib = Library::scan();
                        let _ = lib.save_index();
                        lib
                    });
                    msess_core::release_memory();
                    Arc::new(RwLock::new(lib))
                })
                    .await
                    .map_err(|e| Error::Internal(e.to_string()))
            })
            .await
            .cloned()
    }
}

/// Run `f` against the library on the blocking pool.
async fn read<T, F>(state: &AppState, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&Library) -> CmdResult<T> + Send + 'static,
{
    let lib = state.lib().await?;
    tauri::async_runtime::spawn_blocking(move || {
        let guard = lib.read().map_err(|e| Error::Internal(e.to_string()))?;
        f(&guard)
    })
    .await
    .map_err(|e| Error::Internal(e.to_string()))?
}

async fn write<T, F>(state: &AppState, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Library) -> CmdResult<T> + Send + 'static,
{
    let lib = state.lib().await?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = lib.write().map_err(|e| Error::Internal(e.to_string()))?;
        f(&mut guard)
    })
    .await
    .map_err(|e| Error::Internal(e.to_string()))?
}

// ── background pass ─────────────────────────────────────────────────────

/// Emitted when sessions appeared, vanished, or changed; the UI refetches.
const LIBRARY_EVENT: &str = "library://changed";
/// Emitted whenever derived titles change; the UI refetches visible rows.
const TITLES_EVENT: &str = "library://titles";
const TITLE_CHUNK: usize = 12;
const SEARCH_CHUNK: usize = 6;
/// Focus changes within this window don't trigger another pass.
const FOCUS_DEBOUNCE: Duration = Duration::from_secs(5);

/// Bring the list up to date (only changed files are read), then derive
/// missing titles, then cache searchable text. One pass at a time: a pass
/// asked for while one runs is skipped (the running one covers it), unless
/// `force` (a rescan) waits for it to finish.
fn spawn_background(handle: AppHandle, lib: Shared, gate: Arc<Mutex<Option<Instant>>>, force: bool) {
    tauri::async_runtime::spawn_blocking(move || {
        let guard = if force {
            gate.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        } else {
            match gate.try_lock() {
                Ok(g) => g,
                Err(_) => return,
            }
        };
        let mut guard = guard;
        if !force && guard.is_some_and(|t| t.elapsed() < FOCUS_DEBOUNCE) {
            return;
        }
        *guard = Some(Instant::now());
        refresh(&handle, &lib);
        measure_sizes(&handle, &lib);
        derive_titles(&handle, &lib);
        index_search(&lib);
        msess_core::release_memory();
    });
}

/// Re-read changed sessions without holding the library while stores are
/// read; swap the result in under a short write lock.
fn refresh(handle: &AppHandle, lib: &Shared) {
    let (all, known) = match lib.read() {
        Ok(l) => (sources::sources(), l.known()),
        Err(_) => return,
    };
    let found = index::discover(&all, &known);
    let changed = match lib.write() {
        Ok(mut l) => l.apply(all, found),
        Err(_) => return,
    };
    if changed {
        if let Ok(l) = lib.read() {
            let _ = l.save_index();
        }
        let _ = handle.emit(LIBRARY_EVENT, ());
    }
}

/// Measure database-backed sessions (OpenCode) that changed: reading their
/// rows takes a while, so it happens here rather than while listing.
fn measure_sizes(handle: &AppHandle, lib: &Shared) {
    let todo = match lib.read() {
        Ok(l) => l.unmeasured(),
        Err(_) => return,
    };
    if todo.is_empty() {
        return;
    }
    let ids: Vec<String> = todo.iter().map(|(_, id)| id.clone()).collect();
    let sizes = storage::opencode_sizes(&ids);
    let by_key: std::collections::HashMap<String, u64> =
        todo.into_iter().filter_map(|(k, id)| Some((k, *sizes.get(&id)?))).collect();
    if let Ok(mut l) = lib.write() {
        l.set_sizes(&by_key);
        let _ = l.save_index();
    }
    let _ = handle.emit(LIBRARY_EVENT, ());
}

/// Give untitled sessions their first prompt as a title: cached ones at once,
/// the rest parsed a few at a time (one transcript in memory at a time),
/// with an event after each chunk so the list fills in live.
fn derive_titles(handle: &AppHandle, lib: &Shared) {
    let Some(path) = titles::cache_path() else { return };
    let mut cache = TitleCache::load(&path);
    let todo = match lib.write() {
        Ok(mut l) => l.apply_title_cache(&cache),
        Err(_) => return,
    };
    let _ = handle.emit(TITLES_EVENT, ());
    for chunk in todo.chunks(TITLE_CHUNK) {
        let derived: Vec<(String, String, String)> = {
            let Ok(l) = lib.read() else { return };
            chunk
                .iter()
                .map(|(k, c)| (k.clone(), c.clone(), l.derive_title(k).unwrap_or_default()))
                .collect()
        };
        if let Ok(mut l) = lib.write() {
            for (k, c, t) in derived {
                cache.insert(k.clone(), c, t.clone());
                l.set_derived_title(k, t);
            }
        }
        let _ = handle.emit(TITLES_EVENT, ());
    }
    if let Ok(l) = lib.read() {
        cache.retain_keys(&l.keys());
    }
    let _ = cache.save(&path);
}

/// Cache searchable text for sessions whose cache is missing or stale, a few
/// at a time (the read lock is released between chunks so moves and rescans
/// never wait long). Only the first launch, or a rescan, has much to do.
fn index_search(lib: &Shared) {
    let todo = match lib.read() {
        Ok(l) => l.search_todo(),
        Err(_) => return,
    };
    for chunk in todo.chunks(SEARCH_CHUNK) {
        let Ok(l) = lib.read() else { return };
        for key in chunk {
            l.index_for_search(key);
        }
        drop(l);
        msess_core::release_memory();
    }
    if let Ok(l) = lib.read() {
        l.finish_search_index();
    }
}

// ── settings ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    terminal: String,
    default_mode: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { terminal: String::new(), default_mode: "copy".into() }
    }
}

fn load_settings(state: &AppState) -> Settings {
    let path = state.settings_path.read().ok().and_then(|p| p.clone());
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn preferred_terminal(state: &AppState) -> Option<String> {
    Some(load_settings(state).terminal).filter(|t| !t.trim().is_empty())
}

// ── commands ────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryStatus {
    sessions: usize,
    scanned_at: chrono::DateTime<chrono::Utc>,
}

#[tauri::command]
async fn status(state: State<'_, AppState>) -> CmdResult<LibraryStatus> {
    read(&state, |l| Ok(LibraryStatus { sessions: l.len(), scanned_at: l.scanned_at() })).await
}

/// Re-read everything from scratch: forget the saved list and search cache.
/// Stores are read outside the library lock; only the swap blocks commands.
#[tauri::command]
async fn rescan(app: AppHandle, state: State<'_, AppState>) -> CmdResult<LibraryStatus> {
    let lib = state.lib().await?;
    let shared = lib.clone();
    let status = tauri::async_runtime::spawn_blocking(move || {
        if let Ok(l) = shared.read() {
            l.clear_caches();
        }
        let all = sources::sources();
        let found = index::discover(&all, &index::Known::default());
        let mut l = shared.write().map_err(|e| Error::Internal(e.to_string()))?;
        l.apply(all, found);
        let _ = l.save_index();
        Ok::<_, Error>(LibraryStatus { sessions: l.len(), scanned_at: l.scanned_at() })
    })
    .await
    .map_err(|e| Error::Internal(e.to_string()))??;
    spawn_background(app, lib, state.background.clone(), true);
    Ok(status)
}

#[tauri::command]
async fn agents(state: State<'_, AppState>) -> CmdResult<Vec<AgentInfo>> {
    read(&state, |l| Ok(l.agents())).await
}

#[tauri::command]
async fn projects(state: State<'_, AppState>) -> CmdResult<Vec<ProjectInfo>> {
    read(&state, |l| Ok(l.projects())).await
}

#[tauri::command]
async fn list_sessions(state: State<'_, AppState>, query: SessionQuery) -> CmdResult<Page<SessionSummary>> {
    read(&state, move |l| Ok(l.list(&query))).await
}

#[tauri::command]
async fn session_detail(state: State<'_, AppState>, key: String) -> CmdResult<SessionDetail> {
    read(&state, move |l| l.detail(&key)).await
}

#[tauri::command]
async fn session_messages(
    state: State<'_, AppState>,
    key: String,
    offset: usize,
    limit: usize,
) -> CmdResult<Page<MessageItem>> {
    read(&state, move |l| l.messages(&key, offset, limit)).await
}

#[tauri::command]
async fn block_full(state: State<'_, AppState>, key: String, message: usize, block: usize) -> CmdResult<String> {
    read(&state, move |l| l.block_full(&key, message, block)).await
}

#[tauri::command]
async fn search_content(state: State<'_, AppState>, pattern: String, limit: usize) -> CmdResult<Vec<ContentHit>> {
    read(&state, move |l| {
        let hits = l.search_content(&pattern, limit, 400);
        msess_core::release_memory();
        Ok(hits)
    })
    .await
}

/// Change a session's pins, tags, note, or title (stored only by msess).
#[tauri::command]
async fn annotate(state: State<'_, AppState>, key: String, patch: AnnotationPatch) -> CmdResult<SessionSummary> {
    write(&state, move |l| l.annotate(&key, &patch)).await
}

#[tauri::command]
async fn tags(state: State<'_, AppState>) -> CmdResult<Vec<TagInfo>> {
    read(&state, |l| Ok(l.tags())).await
}

/// Delete sessions (to the system trash unless `permanent`).
#[tauri::command]
async fn delete_sessions(state: State<'_, AppState>, request: DeleteRequest) -> CmdResult<DeleteResult> {
    write(&state, move |l| l.delete(&request)).await
}

/// The model `target` continues a moved session with, when msess can tell
/// (OpenCode), so the dialog can warn about free-tier limits.
#[tauri::command]
fn target_model(target: String) -> Option<TargetModel> {
    msess_core::agents::target_model(&target)
}

#[tauri::command]
async fn transfer(state: State<'_, AppState>, request: TransferRequest) -> CmdResult<TransferResult> {
    write(&state, move |l| l.transfer(&request)).await
}

/// What a move would carry with `fit` (tokens, calls, images), before writing.
#[tauri::command]
async fn estimate_transfer(
    state: State<'_, AppState>,
    key: String,
    range: Option<(usize, usize)>,
    fit: FitOptions,
) -> CmdResult<TransferEstimate> {
    read(&state, move |l| l.estimate_transfer(&key, range, &fit)).await
}

#[tauri::command]
async fn open_session(state: State<'_, AppState>, key: String) -> CmdResult<String> {
    let terminal = preferred_terminal(&state);
    read(&state, move |l| {
        let (argv, cwd, env) = l.resume_argv(&key)?;
        launch::open_in_terminal(&argv, cwd.as_deref(), &env, terminal.as_deref())
    })
    .await
}

/// Open a session by agent + id. The argv comes from the resume table,
/// never from the frontend.
#[tauri::command]
async fn open_agent_session(
    state: State<'_, AppState>,
    agent: String,
    id: String,
    cwd: Option<String>,
) -> CmdResult<String> {
    let terminal = preferred_terminal(&state);
    read(&state, move |l| {
        let (argv, env) = l.resume_in(&agent, &id)?;
        launch::open_in_terminal(&argv, cwd.as_deref(), &env, terminal.as_deref())
    })
    .await
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    load_settings(&state)
}

#[tauri::command]
fn set_settings(state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    let path = state.settings_path.read().ok().and_then(|p| p.clone());
    let Some(path) = path else {
        return Err(Error::Internal("no config directory".into()));
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(&settings).map_err(|e| Error::Internal(e.to_string()))?;
    std::fs::write(&path, text)?;
    Ok(settings)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Desktop-launched apps get a minimal PATH; agents live in ~/.local/bin,
    // npm globals, etc. Do this before any threads start.
    launch::adopt_login_shell_path();

    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            let state = app.state::<AppState>();
            if let Ok(dir) = app.path().app_config_dir()
                && let Ok(mut p) = state.settings_path.write()
            {
                *p = Some(dir.join("settings.json"));
            }
            // Load the library now so it's ready by the time the UI asks,
            // then bring it up to date in the background.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<AppState>();
                if let Ok(lib) = state.lib().await {
                    spawn_background(handle.clone(), lib, state.background.clone(), true);
                }
            });
            Ok(())
        })
        // Coming back to the window is when sessions made elsewhere matter:
        // a cheap pass (only changed files are read) picks them up.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(true) = event {
                let handle = window.app_handle().clone();
                let state = handle.state::<AppState>();
                if let Some(lib) = state.library.get().cloned() {
                    spawn_background(handle.clone(), lib, state.background.clone(), false);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            status,
            rescan,
            agents,
            projects,
            list_sessions,
            session_detail,
            session_messages,
            block_full,
            search_content,
            annotate,
            tags,
            delete_sessions,
            transfer,
            estimate_transfer,
            target_model,
            open_session,
            open_agent_session,
            get_settings,
            set_settings,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("msess failed to start: {e}");
            std::process::exit(1);
        });
}
