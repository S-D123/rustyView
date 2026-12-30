use crate::{blocking, Reply};
use rustyview_core::DocId;
use rustyview_storage::{supported, Library, Recent};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{ipc::Response, AppHandle, Manager};

pub struct Files {
    database: PathBuf,
    library: Mutex<Reply<Library>>,
    allowed: Mutex<HashSet<DocId>>,
}

#[derive(Serialize)]
pub struct Entry {
    id: DocId,
    name: String,
    size: u64,
    created: Option<u64>,
    modified: u64,
    pdf: bool,
}

impl Files {
    pub fn grant_output(&self, path: &Path) -> Reply<Entry> {
        let file = entry(path).ok_or("Saved file unavailable")?;
        self.allowed
            .lock()
            .map_err(|_| "File list unavailable")?
            .insert(file.id.clone());
        Ok(file)
    }
    pub fn new(database: PathBuf) -> Self {
        let library = Library::load(&database).map_err(|e| e.to_string());
        let allowed = library
            .iter()
            .flat_map(|db| db.recent.iter().map(|r| r.id.clone()))
            .collect();
        Self {
            database,
            library: Mutex::new(library),
            allowed: Mutex::new(allowed),
        }
    }
    pub fn path(&self, id: &DocId, pdf: bool) -> Reply<PathBuf> {
        if !self
            .allowed
            .lock()
            .map_err(|_| "File list unavailable")?
            .contains(id)
        {
            return Err("Select this file first".into());
        }
        let path = PathBuf::from(id.0.strip_prefix("file:").ok_or("Invalid file ID")?);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Invalid file name")?;
        if !supported(name)
            || name.to_ascii_lowercase().ends_with(".pdf") != pdf
            || !path.is_file()
            || path.canonicalize().map_err(|e| e.to_string())? != path
        {
            return Err("File moved or unavailable. Select the original again.".into());
        }
        Ok(path)
    }
}

fn entry(path: &Path) -> Option<Entry> {
    let path = path.canonicalize().ok()?;
    let name = path.file_name()?.to_str()?.to_owned();
    if !supported(&name) {
        return None;
    }
    let metadata = fs::metadata(&path).ok()?;
    if !metadata.is_file() {
        return None;
    }
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    Some(Entry {
        id: DocId(format!("file:{}", path.to_str()?)),
        pdf: name.to_ascii_lowercase().ends_with(".pdf"),
        name,
        size: metadata.len(),
        created: metadata
            .created()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as u64),
        modified,
    })
}

#[tauri::command]
pub async fn recent_files(app: AppHandle) -> Reply<(Vec<Recent>, Vec<Entry>)> {
    blocking(move || {
        let state = app.state::<Files>();
        let recent = state
            .library
            .lock()
            .map_err(|_| "History unavailable")?
            .as_ref()
            .map_err(Clone::clone)?
            .recent
            .clone();
        let files = recent
            .iter()
            .filter_map(|r| entry(Path::new(r.id.0.strip_prefix("file:")?)))
            .filter(|f| state.allowed.lock().is_ok_and(|a| a.contains(&f.id)))
            .collect();
        Ok((recent, files))
    })
    .await
}

#[cfg(desktop)]
fn scan(root: PathBuf) -> Reply<Vec<Entry>> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let mut dirs = vec![root.clone()];
    let mut visited = HashSet::new();
    let mut files = Vec::new();
    while let Some(dir) = dirs.pop() {
        let dir = dir.canonicalize().map_err(|e| e.to_string())?;
        if !dir.starts_with(&root) || !visited.insert(dir.clone()) {
            continue;
        }
        for item in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let item = item.map_err(|e| e.to_string())?;
            let kind = item.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                dirs.push(item.path())
            } else if kind.is_file() {
                if let Some(f) = entry(&item.path()) {
                    if f.id
                        .0
                        .strip_prefix("file:")
                        .is_some_and(|path| Path::new(path).starts_with(&root))
                    {
                        files.push(f)
                    }
                }
            }
        }
    }
    Ok(files)
}

#[tauri::command]
pub async fn pick_files(app: AppHandle, folder: bool) -> Reply<Option<(String, Vec<Entry>)>> {
    #[cfg(desktop)]
    return blocking(move || {
        let picker = rfd::FileDialog::new();
        let (group, files) = if folder {
            let Some(dir) = picker.pick_folder() else {
                return Ok(None);
            };
            let group = dir
                .file_name()
                .unwrap_or(dir.as_os_str())
                .to_string_lossy()
                .into_owned();
            (group, scan(dir)?)
        } else {
            let Some(paths) = picker
                .add_filter("PDF and images", &["pdf", "jpg", "jpeg", "png", "webp"])
                .pick_files()
            else {
                return Ok(None);
            };
            (
                String::new(),
                paths.iter().filter_map(|path| entry(path)).collect(),
            )
        };
        app.state::<Files>()
            .allowed
            .lock()
            .map_err(|_| "File list unavailable")?
            .extend(files.iter().map(|f| f.id.clone()));
        Ok(Some((group, files)))
    })
    .await;
    #[cfg(mobile)]
    {
        let _ = (app, folder);
        Ok(None)
    }
}

#[tauri::command]
pub async fn read_image(app: AppHandle, id: DocId) -> Reply<Response> {
    blocking(move || {
        let path = app.state::<Files>().path(&id, false)?;
        fs::read(path).map(Response::new).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn position(app: AppHandle, item: Recent) -> Reply<()> {
    blocking(move || {
        let state = app.state::<Files>();
        if !item.id.0.starts_with("demo:")
            && !state
                .allowed
                .lock()
                .map_err(|_| "File list unavailable")?
                .contains(&item.id)
        {
            return Err("Unknown document".into());
        }
        let mut library = state.library.lock().map_err(|_| "History unavailable")?;
        let db = library.as_mut().map_err(|e| e.clone())?;
        db.remember(&state.database, item)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn save_conversion(request: tauri::ipc::Request<'_>) -> Reply<bool> {
    #[cfg(mobile)]
    return Err("Use local export on mobile".into());
    #[cfg(desktop)]
    {
        use std::io::Write;
        let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
            return Err("Expected file bytes".into());
        };
        let ext = request
            .headers()
            .get("x-format")
            .and_then(|s| s.to_str().ok())
            .unwrap_or("");
        if bytes.is_empty() || !matches!(ext, "jpg" | "webp" | "png" | "txt" | "pdf") {
            return Err("Invalid conversion output".into());
        }
        let ext = ext.to_owned();
        let data = bytes.clone();
        blocking(move || {
            let Some(mut path) = rfd::FileDialog::new()
                .set_title("Save converted copy")
                .set_file_name(format!("converted.{ext}"))
                .add_filter(ext.to_uppercase(), &[ext.as_str()])
                .save_file()
            else {
                return Ok(false);
            };
            if path.extension().is_none() {
                path.set_extension(&ext);
            }
            if !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(&ext))
            {
                return Err(format!("Choose a .{ext} file"));
            }
            let mut tmp =
                tempfile::NamedTempFile::new_in(path.parent().ok_or("Invalid destination")?)
                    .map_err(|e| e.to_string())?;
            tmp.write_all(&data)
                .and_then(|_| tmp.as_file().sync_all())
                .map_err(|e| e.to_string())?;
            tmp.persist_noclobber(path)
                .map_err(|e| format!("Choose a new file name. {e}"))?;
            Ok(true)
        })
        .await
    }
}

#[cfg(all(test, desktop))]
#[test]
fn scan_only_returns_supported_files_inside_the_selected_folder() {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("library");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("book.pdf"), b"book").unwrap();
    fs::write(folder.join("notes.txt"), b"notes").unwrap();
    fs::write(parent.path().join("outside.pdf"), b"outside").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(parent.path(), folder.join("link")).unwrap();
    let entries = scan(folder).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "book.pdf");
}
