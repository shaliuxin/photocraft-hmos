//! HarmonyOS file access for the 0.24.1 editor.
//!
//! Upstream 0.24.1 replaced the app's per-operation picker closures (`Services::pick_open`,
//! `pick_save`, `pick_folder`, …) with the generic [`craft::host::Files`] trait: the engine
//! builds a [`PickRequest`] and asks the host to run a picker; answers arrive as [`Picked`].
//! The ArkTS side already implements every dialog the requests need (`open`, `import`,
//! `save_default`, `folder`, `write` in Index.ets), so this module is a thin translation
//! layer plus the staging area for opened files.
//!
//! * Open / OpenMany → the bridge's `open` kind (ArkTS offers the files-vs-gallery chooser,
//!   see Index.openFile) or `import` (straight to the file manager, see Index.importFile),
//!   depending on the request purpose. The chosen bytes are staged inside the app's sandbox
//!   folder under `<files>/stage-open/<pick-id>/<name>`; the engine receives [`Picked::Paths`]
//!   so `open_dialog_as_smart_object` (which demands paths) and Open Recent keep working.
//! * Save → the bridge's `save_default` kind. ArkTS stores the chosen save target under a
//!   persistent `save-default/<id>/<name>` key (see savePicker.ets), which survives repeated
//!   saves, so the engine's `st.path`-based save-in-place flow keeps working.
//! * Folder → the bridge's `folder` kind (output = the app's document folder, input = a fresh
//!   sandbox folder); the answer is granted to the engine's sandbox allow-list.
//! * [`OhosCandidates`] feeds the on-demand CJK font loader with the HarmonyOS Sans faces.
//!   craft's [`craft::ui::fonts::SystemCandidates`] would find nothing on HarmonyOS (its Linux
//!   path scan looks for Noto/WQY files and falls back to fontconfig, which HarmonyOS does not
//!   provide), so the host supplies the system faces directly.

use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use craft::host::{
    FileError, Files, Picked, PendingPick, PickId, PickKind, PickRequest, WriteIntent,
};

use crate::bridge;

/// Shared pick state: the engine drains answers while a pick thread blocks on the bridge.
#[derive(Default)]
struct PickState {
    /// Answers produced by a pick thread, by id.
    answers: Mutex<HashMap<u64, Picked>>,
    /// Pick requests waiting for an ArkTS answer, oldest first.
    pending: Mutex<VecDeque<(u64, PickRequest)>>,
    next_id: AtomicU64,
    /// Last answered folder per purpose, so the engine's folder memory keeps working.
    folders: Mutex<HashMap<String, PathBuf>>,
}

/// Files staged for the engine from Open/OpenMany answers. `<files>/stage-open/<pick-id>/<name>`.
#[derive(Clone, Default)]
struct StagedOpen {
    dir: PathBuf,
    counter: Arc<AtomicU64>,
}

/// HarmonyOS file access: every picker goes through the bridge to ArkTS; byte writes go
/// through the host writer installed by `export_write::install` (private sandbox paths
/// stay on disk, public paths go to the ArkTS `write` bridge).
#[derive(Default)]
pub struct HarmonyFiles {
    state: Arc<PickState>,
    staging: StagedOpen,
}

impl HarmonyFiles {
    pub fn new(files_dir: &str) -> Self {
        Self {
            state: Arc::new(PickState::default()),
            staging: StagedOpen {
                dir: Path::new(files_dir).join("stage-open"),
                counter: Arc::new(AtomicU64::new(1)),
            },
        }
    }

    fn next_pick_id(&self) -> u64 {
        self.state.next_id.fetch_add(1, Ordering::Relaxed)
    }

    fn answer(&self, id: u64, picked: Picked) {
        self.state
            .answers
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id, picked);
        self.state
            .pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|(pending, _)| *pending != id);
    }

    /// Run one picker on a background thread: the bridge request blocks until ArkTS
    /// answers (or `bridge::cancel` wakes it with "cancelled").
    fn spawn_pick(&self, id: u64, request: PickRequest, write: Option<Vec<u8>>) {
        let state = Arc::clone(&self.state);
        let staging = self.staging.clone();
        let result = std::thread::Builder::new()
            .name("photocraft-pick".into())
            .spawn(move || {
                let picked = run_pick(&state, &staging, id, request, write);
                state
                    .answers
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(id, picked);
                state
                    .pending
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .retain(|(pending, _)| *pending != id);
            });
        if let Err(error) = result {
            self.answer(id, Picked::Failed(format!("Cannot start picker: {error}")));
        }
    }
}

/// Translate a [`PickRequest`] into the bridge call ArkTS understands and back into a
/// [`Picked`]. Runs on the pick thread.
fn run_pick(
    state: &PickState,
    staging: &StagedOpen,
    id: u64,
    request: PickRequest,
    write: Option<Vec<u8>>,
) -> Picked {
    match request.kind {
        PickKind::Open | PickKind::OpenMany => {
            // "document" is the main-document purpose: ArkTS shows its files-vs-gallery
            // chooser (Index.openFile). Any other purpose (import, presets, scripts)
            // skips the chooser and opens the system file manager directly (Index.importFile).
            let kind = if request.purpose == "document" {
                "open"
            } else {
                "import"
            };
            match bridge::request(kind, "", &[]) {
                Ok((name, bytes)) => match stage_bytes(staging, id, name.as_str(), &bytes) {
                    Ok(path) => Picked::Paths(vec![path]),
                    Err(error) => Picked::Failed(error),
                },
                Err(error) => classify_error(error),
            }
        }
        PickKind::Save => {
            let suggested = request.file_name.clone().unwrap_or_default();
            match bridge::request("save_default", &suggested, &[]) {
                Ok((name, _)) => {
                    if let Some(bytes) = write {
                        // The engine handed us bytes to write for this save; route them
                        // through the same `write` bridge the persistent save key
                        // resolves to (savePicker keeps save-default keys for the page).
                        let _ = bridge::request("write", &name, &bytes);
                    }
                    Picked::Saved {
                        path: PathBuf::from(name),
                        file_type: None,
                    }
                }
                Err(error) => classify_error(error),
            }
        }
        PickKind::Folder => {
            let text = if request.purpose == "export" {
                "output"
            } else {
                "input"
            };
            match bridge::request("folder", text, &[]) {
                Ok((path, _)) => {
                    crate::sandbox_paths::grant(&path);
                    state
                        .folders
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .insert(request.purpose.clone(), PathBuf::from(&path));
                    Picked::Paths(vec![PathBuf::from(path)])
                }
                Err(error) => classify_error(error),
            }
        }
    }
}

/// Stage the picked bytes under `<files>/stage-open/<pick-id>/<name>`, with a counter
/// suffix so same-name answers inside one pick never clobber each other.
fn stage_bytes(staging: &StagedOpen, id: u64, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let name = Path::new(name)
        .file_name()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dropped-file"));
    let name = PathBuf::from(format!(
        "{}-{}{}",
        name.file_stem()
            .map_or(String::new(), |s| s.to_string_lossy().into_owned()),
        staging.counter.fetch_add(1, Ordering::Relaxed),
        name.extension()
            .map_or(String::new(), |e| format!(".{}", e.to_string_lossy()))
    ));
    let dir = staging.dir.join(id.to_string());
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Cannot stage {}: {e}", name.display()))?;
    let path = dir.join(name);
    std::fs::write(&path, bytes)
        .map_err(|e| format!("Cannot write staged {}: {e}", path.display()))?;
    Ok(path)
}

fn classify_error(error: String) -> Picked {
    if error == "cancelled" {
        Picked::Cancelled
    } else {
        Picked::Failed(error)
    }
}

impl Files for HarmonyFiles {
    fn pick(&self, request: PickRequest) -> PickId {
        let id = self.next_pick_id();
        self.state
            .pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push_back((id, request.clone()));
        self.spawn_pick(id, request, None);
        PickId(id)
    }

    fn take_answer(&self, id: PickId) -> Option<Picked> {
        self.state
            .answers
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id.0)
    }

    fn forget(&self, id: PickId) {
        self.state
            .answers
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&id.0);
        self.state
            .pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|(pending, _)| *pending != id.0);
    }

    fn pending_pick(&self) -> Option<PendingPick> {
        let pending = self.state.pending.lock().unwrap_or_else(|p| p.into_inner());
        let (_, request) = pending.front()?.clone();
        Some(PendingPick {
            request,
            sheet: false,
        })
    }

    fn read(&self, path: &Path) -> Result<Vec<u8>, FileError> {
        std::fs::read(path).map_err(Into::into)
    }

    fn write(&self, path: &Path, bytes: &[u8], _intent: WriteIntent) -> Result<bool, FileError> {
        // Save answers are persistent `save-default/<id>/<name>` keys: the write bridge
        // resolves them through ArkTS SaveTargets (a save-default key survives, so a
        // repeated save reuses the same target). Any other path is a real sandbox path
        // (staged open files, granted folders) and goes through the atomic writer,
        // which routes private paths to disk and public paths to the export bridge.
        let text = path.to_string_lossy();
        if text.starts_with("save-default/") || text.starts_with("save-as/") {
            bridge::request("write", &text, bytes)
                .map(|_| true)
                .map_err(|e| FileError::Other(e))
        } else {
            photocraft_format::atomic_write(path, bytes)
                .map(|_| true)
                .map_err(Into::into)
        }
    }

    fn last_folder(&self, purpose: &str) -> Option<PathBuf> {
        self.state
            .folders
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(purpose)
            .cloned()
    }

    fn save(&self, request: PickRequest, bytes: Vec<u8>) -> PickId {
        // The engine only calls this when it wants the host to write the bytes itself.
        // HarmonyOS save targets are persistent keys; ask ArkTS and write through the
        // write bridge on a background thread.
        let id = self.next_pick_id();
        self.state
            .pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push_back((id, request.clone()));
        self.spawn_pick(id, request, Some(bytes));
        PickId(id)
    }

    fn can_pick(&self) -> bool {
        true
    }

    fn browser_saves(&self) -> bool {
        false
    }
}

/// On-demand CJK font candidates for HarmonyOS.
pub struct OhosCandidates;

impl craft::ui::fonts::FontCandidates for OhosCandidates {
    fn files(&self, script: &str, han: Option<craft::i18n::Han>) -> Vec<PathBuf> {
        // The HarmonyOS Sans faces ship with the system; craft's SystemCandidates would
        // scan Linux font directories and find nothing (HarmonyOS has no fontconfig).
        let mut files: Vec<PathBuf> = [
            "/system/fonts/HarmonyOS_Sans_SC.ttf",
            "/system/fonts/HarmonyOS_Sans_TC.ttf",
        ]
        .into_iter()
        .filter(|path| Path::new(path).exists())
        .map(PathBuf::from)
        .collect();
        // Let craft contribute anything it can find too (it will find nothing on OHOS,
        // but the delegation costs nothing and keeps the contract identical).
        files.extend(craft::ui::fonts::SystemCandidates.files(script, han));
        files
    }

    fn covers(&self, data: &[u8], c: char) -> Option<u32> {
        craft::ui::fonts::SystemCandidates.covers(data, c)
    }
}