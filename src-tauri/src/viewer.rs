use crate::{blocking, files::Files, pdfium_path, Reply};
use rustyview_core::{DocId, DocumentInfo};
use rustyview_engine::{Destination, OpenDocument, PageRef, PdfWorker, Renderer, TextRun};
use std::{collections::HashMap, sync::Mutex};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Manager,
};

#[derive(Default)]
pub struct Engine {
    worker: Mutex<Option<PdfWorker>>,
    documents: Mutex<HashMap<DocId, Session>>,
}
struct Session {
    doc: OpenDocument,
    original: Option<Destination>,
    staged: Vec<Vec<u8>>,
}

#[tauri::command]
pub async fn open_document(app: AppHandle, request: Request<'_>) -> Reply<DocumentInfo> {
    // Desktop paths must come from the picker. Samples and mobile imports use raw bytes.
    enum Source {
        Bytes(Vec<u8>),
        File(DocId),
    }
    let source = match request.body() {
        InvokeBody::Raw(data) => Source::Bytes(data.clone()),
        // Android transports typed arrays as JSON through WebView postMessage.
        InvokeBody::Json(obj) if obj.is_array() => Source::Bytes(
            obj.as_array()
                .unwrap()
                .iter()
                .map(|n| {
                    n.as_u64()
                        .and_then(|v| u8::try_from(v).ok())
                        .ok_or("Invalid byte")
                })
                .collect::<Result<Vec<_>, _>>()?,
        ),
        InvokeBody::Json(obj) => Source::File(DocId(
            obj["id"].as_str().ok_or("Missing file ID")?.to_owned(),
        )),
    };
    blocking(move || {
        let state = app.state::<Engine>();
        let worker = {
            let mut slot = state.worker.lock().map_err(|_| "Worker unavailable")?;
            if slot.is_none() {
                *slot = Some(PdfWorker::start(pdfium_path(&app)?).map_err(|e| e.to_string())?);
            }
            slot.as_ref().unwrap().clone()
        };
        let (doc, original) = match source {
            Source::Bytes(data) => (worker.open_bytes(data), None),
            Source::File(id) => {
                let path = app.state::<Files>().path(&id, true)?;
                let destination = Destination::new(path.clone()).map_err(|e| e.to_string())?;
                (worker.open(path), Some(destination))
            }
        };
        let doc = doc.map_err(|e| e.to_string())?;
        let info = doc.info().clone();
        state
            .documents
            .lock()
            .map_err(|_| "Document list unavailable")?
            .insert(
                info.id.clone(),
                Session {
                    doc,
                    original,
                    staged: Vec::new(),
                },
            );
        Ok(info)
    })
    .await
}

#[tauri::command]
pub async fn render_page(
    app: AppHandle,
    id: DocId,
    index: u32,
    width: u32,
    height: u32,
) -> Reply<Response> {
    blocking(move || {
        let state = app.state::<Engine>();
        let mut docs = state
            .documents
            .lock()
            .map_err(|_| "Document list unavailable")?;
        let doc = docs.get_mut(&id).ok_or("Document closed")?;
        render(&mut doc.doc, index, width, height).map(Response::new)
    })
    .await
}

fn render(doc: &mut impl Renderer, index: u32, width: u32, height: u32) -> Reply<Vec<u8>> {
    if width == 0 || height == 0 {
        return Err("Empty viewport".into());
    }
    let page = doc.page_info(index).map_err(|e| e.to_string())?;
    let scale = (width as f32 / page.width)
        .min(height as f32 / page.height)
        .min(4096. / page.width.max(page.height));
    let mut image = doc.render_page(index, scale).map_err(|e| e.to_string())?;
    // Append dimensions so the RGBA buffer can cross IPC without JSON or a second pixel copy.
    image.pixels.extend(image.width.to_le_bytes());
    image.pixels.extend(image.height.to_le_bytes());
    Ok(image.pixels)
}

#[tauri::command]
pub async fn close_document(app: AppHandle, id: DocId) -> Reply<()> {
    blocking(move || {
        app.state::<Engine>()
            .documents
            .lock()
            .map_err(|_| "Document list unavailable")?
            .remove(&id);
        Ok(())
    })
    .await
}

#[test]
#[ignore = "requires PDFIUM_LIBRARY"]
fn binary_frame_contains_pixels_and_dimensions() {
    let worker = PdfWorker::start(std::env::var_os("PDFIUM_LIBRARY").unwrap()).unwrap();
    let mut doc = worker
        .open_bytes(include_bytes!("../../ui/public/samples/Design Systems.pdf").to_vec())
        .unwrap();
    let bytes = render(&mut doc, 0, 210, 300).unwrap();
    assert_eq!(bytes.len(), 210 * 280 * 4 + 8);
    assert_eq!(&bytes[bytes.len() - 8..], &[210, 0, 0, 0, 24, 1, 0, 0]);
    assert!(render(&mut doc, 4, 210, 300).is_err());
}
#[tauri::command]
pub async fn page_text(app: AppHandle, id: DocId, index: u32) -> Reply<Vec<TextRun>> {
    blocking(move || {
        let state = app.state::<Engine>();
        let docs = state
            .documents
            .lock()
            .map_err(|_| "Document list unavailable")?;
        docs.get(&id)
            .ok_or("Document closed")?
            .doc
            .text(index)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn export_pdf(app: AppHandle, id: DocId, pages: Vec<PageRef>) -> Reply<Response> {
    blocking(move || {
        let state = app.state::<Engine>();
        let docs = state
            .documents
            .lock()
            .map_err(|_| "Document list unavailable")?;
        docs.get(&id)
            .ok_or("Document closed")?
            .doc
            .export(pages)
            .map(Response::new)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn has_form(app: AppHandle, id: DocId) -> Reply<bool> {
    blocking(move || {
        let state = app.state::<Engine>();
        let docs = state
            .documents
            .lock()
            .map_err(|_| "Document list unavailable")?;
        docs.get(&id)
            .ok_or("Document closed")?
            .doc
            .has_form()
            .map_err(|e| e.to_string())
    })
    .await
}

// Send each edited PDF over binary IPC instead of expanding it to a JSON array.
#[tauri::command]
pub fn stage_output(state: tauri::State<Engine>, request: Request<'_>) -> Reply<()> {
    let header = |key: &str| {
        request
            .headers()
            .get(key)
            .and_then(|v| v.to_str().ok())
            .ok_or("Missing export header")
    };
    let id = DocId(header("x-document")?.into());
    let index = header("x-part")?
        .parse::<usize>()
        .map_err(|_| "Invalid part")?;
    let mut docs = state
        .documents
        .lock()
        .map_err(|_| "Document list unavailable")?;
    let staged = &mut docs.get_mut(&id).ok_or("Document closed")?.staged;
    if index == 0 {
        staged.clear();
    }
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Expected PDF bytes".into());
    };
    if bytes.is_empty() {
        return Ok(());
    }
    if staged.len() != index {
        return Err("Unexpected part order".into());
    }
    staged.push(bytes.clone());
    Ok(())
}

#[tauri::command]
pub async fn compress_pdf(request: Request<'_>) -> Reply<Response> {
    let preset = match request
        .headers()
        .get("x-preset")
        .and_then(|v| v.to_str().ok())
    {
        Some("Small") => rustyview_compress::Preset::Small,
        Some("Balanced") => rustyview_compress::Preset::Balanced,
        Some("High quality") => rustyview_compress::Preset::HighQuality,
        _ => return Err("Unknown compression preset".into()),
    };
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Expected PDF bytes".into());
    };
    let data = bytes.clone();
    blocking(move || {
        rustyview_compress::compress(&data, preset)
            .map(Response::new)
            .map_err(|e| e.to_string())
    })
    .await
}

#[derive(serde::Serialize)]
pub struct Saved {
    files: Vec<crate::files::Entry>,
    backup: Option<std::path::PathBuf>,
}

#[tauri::command]
pub async fn save_document(
    app: AppHandle,
    id: DocId,
    parts: Vec<Vec<PageRef>>,
    mode: String,
    prepared: bool,
) -> Reply<Option<Saved>> {
    #[cfg(mobile)]
    {
        let _ = (app, id, parts, mode, prepared);
        Err("Use local export on mobile".into())
    }
    #[cfg(desktop)]
    blocking(move || {
        let mut staged = {
            let state = app.state::<Engine>();
            let mut docs = state
                .documents
                .lock()
                .map_err(|_| "Document list unavailable")?;
            std::mem::take(&mut docs.get_mut(&id).ok_or("Document closed")?.staged)
        };
        if !prepared {
            staged.clear();
        }
        if prepared && staged.len() != parts.len() {
            return Err("Incomplete export".into());
        }
        save_on_desktop(app, id, parts, mode, staged)
    })
    .await
}

#[cfg(desktop)]
fn save_on_desktop(
    app: AppHandle,
    id: DocId,
    parts: Vec<Vec<PageRef>>,
    mode: String,
    staged: Vec<Vec<u8>>,
) -> Reply<Option<Saved>> {
    use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
    let state = app.state::<Engine>();
    let sessions = || {
        state
            .documents
            .lock()
            .map_err(|_| "Document list unavailable")
    };
    let (original, name) = {
        let docs = sessions()?;
        let session = docs.get(&id).ok_or("Document closed")?;
        (session.original.clone(), session.doc.info().name.clone())
    };
    if !matches!(mode.as_str(), "save" | "as" | "split" | "compress") {
        return Err("Unknown save operation".into());
    }
    if parts.is_empty() || parts.iter().any(Vec::is_empty) || (parts.len() > 1 && mode != "split") {
        return Err("Select at least one page per output".into());
    }
    let stem = std::path::Path::new(&name)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let destinations = if parts.len() > 1 {
        let Some(dir) = FileDialog::new()
            .set_title("Choose a folder for split PDFs")
            .pick_folder()
        else {
            return Ok(None);
        };
        let mut targets = Vec::new();
        for n in 1..=parts.len() {
            let path = dir.join(format!("{stem}-part-{n}.pdf"));
            if path.try_exists().map_err(|e| e.to_string())? {
                return Err(format!(
                    "{} already exists. Choose another folder.",
                    path.display()
                ));
            }
            targets.push(Destination::new(path).map_err(|e| e.to_string())?);
        }
        targets
    } else {
        let updating_original = mode == "save" && original.is_some();
        let dest = if let Some(dest) = original.filter(|_| updating_original) {
            dest
        } else {
            let Some(mut path) = FileDialog::new()
                .set_file_name(format!("{stem}-copy.pdf"))
                .add_filter("PDF", &["pdf"])
                .save_file()
            else {
                return Ok(None);
            };
            if path.extension().is_none() {
                path.set_extension("pdf");
            }
            if let Ok(existing) = path.canonicalize() {
                if sessions()?
                    .values()
                    .any(|s| s.original.as_ref().is_some_and(|d| d.path() == existing))
                {
                    return Err("Choose a different name from any open PDF".into());
                }
            }
            Destination::new(path).map_err(|e| e.to_string())?
        };
        if !updating_original && dest.path().exists() {
            let message = format!(
                "Replace {}? The previous file will be backed up in the same folder.",
                dest.path()
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            );
            if MessageDialog::new()
                .set_title("Replace PDF?")
                .set_description(message)
                .set_buttons(MessageButtons::YesNo)
                .show()
                != MessageDialogResult::Yes
            {
                return Ok(None);
            }
        }
        vec![dest]
    };
    let mut result = Saved {
        files: vec![],
        backup: None,
    };
    let docs = sessions()?;
    let session = docs.get(&id).ok_or("Document closed")?;
    for (dest, plan) in destinations.into_iter().zip(parts) {
        let saved = if let Some(data) = staged.get(result.files.len()) {
            dest.save_prepared(&session.doc, data, plan.len())
        } else {
            dest.save(&session.doc, plan)
        };
        result.backup = saved.map_err(|e| {
            if result.files.is_empty() {
                e.to_string()
            } else {
                format!("{} parts saved before the error. {e}", result.files.len())
            }
        })?;
        result
            .files
            .push(app.state::<Files>().grant_output(dest.path())?);
    }
    Ok(Some(result))
}

#[test]
#[ignore = "requires PDFIUM_LIBRARY and node tests/markup-smoke.js"]
fn filled_and_annotated_export_round_trip() {
    use rustyview_compress::{compress, Preset};
    let worker = PdfWorker::start(std::env::var_os("PDFIUM_LIBRARY").unwrap()).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target");
    let bytes = std::fs::read(root.join("markup.pdf")).unwrap();
    let original = worker.open(root.join("fields.pdf")).unwrap();
    assert!(original.has_form().unwrap());
    let compressed = compress(&bytes, Preset::Small).unwrap();
    assert!(compressed.len() < bytes.len());
    let output = root.join(format!("proof-{}.pdf", std::process::id()));
    let dest = Destination::new(output.clone()).unwrap();
    assert!(!output.exists());
    dest.save_prepared(&original, &compressed, 1).unwrap();
    let mut saved = worker.open(&output).unwrap();
    assert!(saved.has_form().unwrap());
    let frame = saved.render_page(0, 1.).unwrap();
    let middle = &frame.pixels[4 * 500 * 170..4 * 500 * 400];
    assert!(middle
        .chunks_exact(4)
        .any(|rgb| rgb[0] > 220 && rgb[1] > 175 && rgb[2] < 210));
    assert!(middle
        .chunks_exact(4)
        .any(|rgb| rgb[0] < 80 && rgb[2] > 140));
    drop(saved);
    std::fs::remove_file(output).unwrap();
}
