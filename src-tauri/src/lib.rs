mod files;
mod viewer;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

#[tauri::command]
fn set_dirty(value: bool, dirty: tauri::State<AtomicBool>) {
    dirty.store(value, Ordering::Relaxed);
}

type Reply<T> = Result<T, String>;

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Reply<T> + Send + 'static) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| e.to_string())?
}

fn pdfium_path(app: &AppHandle) -> Reply<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("PDFIUM_LIBRARY") {
        return Ok(path.into());
    }
    let name = if cfg!(windows) {
        "pdfium.dll"
    } else {
        "libpdfium.so"
    };
    if cfg!(target_os = "ios") {
        return Ok(std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("Frameworks")
            .join("libpdfium.dylib"));
    }
    if cfg!(target_os = "android") {
        return Ok(name.into());
    }
    let local = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("native")
        .join(name);
    if local.is_file() {
        return Ok(local);
    }
    Ok(app
        .path()
        .resource_dir()
        .map_err(|e| e.to_string())?
        .join("native")
        .join(name))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    #[cfg(windows)]
    {
        // Wry uses this flag for WebView2 pinch input as well as zoom shortcuts.
        context.config_mut().app.windows[0].zoom_hotkeys_enabled = true;
    }
    tauri::Builder::default()
        .manage(viewer::Engine::default())
        .manage(AtomicBool::new(false))
        .on_window_event(|window, event| {
            #[cfg(desktop)]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<AtomicBool>().load(Ordering::Relaxed)
                    && rfd::MessageDialog::new()
                        .set_title("Unsaved changes")
                        .set_description("Discard unsaved PDF edits and close rustyView?")
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        != rfd::MessageDialogResult::Yes
                {
                    api.prevent_close();
                }
            }
        })
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(files::Files::new(dir.join("library.json")));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_dirty,
            viewer::open_document,
            viewer::render_page,
            viewer::close_document,
            viewer::page_text,
            viewer::save_document,
            viewer::export_pdf,
            viewer::has_form,
            viewer::compress_pdf,
            viewer::stage_output,
            files::recent_files,
            files::pick_files,
            files::read_image,
            files::save_conversion,
            files::position
        ])
        .run(context)
        .expect("Failed to launch rustyView");
}
