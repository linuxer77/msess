//! Tauri shell: thin IPC commands over msess-core.
//!
//! The library is scanned once, in the background, on first use; every
//! command awaits that scan. Blocking work (parsing, writing, spawning) runs
//! on the blocking pool so the UI thread never stalls.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use msess_core::{
    AgentInfo, ContentHit, Error, Library, MessageItem, Page, ProjectInfo, SessionDetail, SessionQuery,
    SessionSummary, TransferRequest, TransferResult, agents, launch,
};
use serde::{Deserialize, Serialize};
use msess_core::titles::{self, TitleCache};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::OnceCell;

type Shared = Arc<RwLock<Library>>;
type CmdResult<T> = Result<T, Error>;

#[derive(Default)]
struct AppState {
    library: OnceCell<Shared>,
    settings_path: RwLock<Option<PathBuf>>,
}

impl AppState {
    async fn lib(&self) -> CmdResult<Shared> {
        self.library
            .get_or_try_init(|| async {
                tauri::async_runtime::spawn_blocking(|| {
                    let lib = Library::scan();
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

// ── background titles ───────────────────────────────────────────────

/// Emitted whenever derived titles change; the UI refetches visible rows.
const TITLES_EVENT: &str = "library://titles";
const TITLE_CHUNK: usize = 12;

/// Give untitled sessions their first prompt as a title: cached ones at once,
/// the rest parsed a few at a time (one transcript in memory at a time),
/// with an event after each chunk so the list fills in live.
fn spawn_title_job(handle: AppHandle, lib: Shared) {
    tauri::async_runtime::spawn_blocking(move || {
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
        msess_core::release_memory();
    });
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

#[tauri::command]
async fn rescan(app: AppHandle, state: State<'_, AppState>) -> CmdResult<LibraryStatus> {
    let status = write(&state, |l| {
        l.rescan();
        Ok(LibraryStatus { sessions: l.len(), scanned_at: l.scanned_at() })
    })
    .await?;
    spawn_title_job(app, state.lib().await?);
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

#[tauri::command]
async fn transfer(state: State<'_, AppState>, request: TransferRequest) -> CmdResult<TransferResult> {
    write(&state, move |l| l.transfer(&request)).await
}

#[tauri::command]
async fn open_session(state: State<'_, AppState>, key: String) -> CmdResult<String> {
    let terminal = preferred_terminal(&state);
    read(&state, move |l| {
        let (argv, cwd) = l.resume_argv(&key)?;
        launch::open_in_terminal(&argv, cwd.as_deref(), terminal.as_deref())
    })
    .await
}

/// Open a session by agent + id. The argv comes from txcript's resume table,
/// never from the frontend.
#[tauri::command]
async fn open_agent_session(
    state: State<'_, AppState>,
    agent: String,
    id: String,
    cwd: Option<String>,
) -> CmdResult<String> {
    let harness = agents::parse(&agent)?;
    let terminal = preferred_terminal(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let (bin, mut args) = msess_core::resume_command(harness, &id);
        args.insert(0, bin);
        launch::open_in_terminal(&args, cwd.as_deref(), terminal.as_deref())
    })
    .await
    .map_err(|e| Error::Internal(e.to_string()))?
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
            // Start the first scan now so it's ready by the time the UI asks.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(lib) = handle.state::<AppState>().lib().await {
                    spawn_title_job(handle.clone(), lib);
                }
            });
            Ok(())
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
            transfer,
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
