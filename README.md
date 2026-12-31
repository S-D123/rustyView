# rustyView

An offline PDF reader and editor for Windows and Linux. The desktop interface and application logic are Rust. egui runs in a native eframe window. PDFium is a separate native library for PDF processing. No Node.js, browser, WebView or JavaScript build is required.

## Run locally

Install stable Rust with Cargo and a native linker. On Windows use the MSVC toolchain and Visual Studio C++ Build Tools. Linux needs the system build tools, OpenGL, X11 or Wayland and a running desktop file portal for file dialogs.

Place a trusted, architecture-matched PDFium library and its notices in the repository's `native/` directory. Use `pdfium.dll` on Windows or `libpdfium.so` on Linux. This directory is local and excluded from Git. The engine uses the PDFium 8179 bindings. To use a different location, set `PDFIUM_LIBRARY` to the library's absolute path.

From the repository root, run

```sh
cargo run --locked -p rustyview
cargo run --locked -p rustyview -- "samples/Design Systems.pdf"
```

The first command opens the library. The second opens a sample PDF directly. If PDFium is missing, one source for the Windows binary used in development is the prebuilt pypdfium2 wheel. This optional extraction step only needs to be done once.

```powershell
python -m pip install --target target/pdfium --only-binary=:all: pypdfium2==5.16.1
New-Item -ItemType Directory -Force native
Copy-Item target/pdfium/pypdfium2_raw/pdfium.dll native/
Copy-Item target/pdfium/pypdfium2-5.16.1.dist-info/licenses native/ -Recurse
```

## Build a portable release

```sh
cargo build --locked --release -p rustyview
```

The build produces `target/release/rustyview.exe` on Windows and `target/release/rustyview` on Linux. For a standalone folder, put `native/` including PDFium notices, `samples/` and [LICENSE-liquid-glass](desktop/LICENSE-liquid-glass) beside the executable. Run the executable directly. The build does not install or launch the app.

## Reading and editing

- Click **Open file**, press **Ctrl+O** in the library, or drop a document into the library. Use **+** to scan a folder for the current session. Select cards with their checkboxes to merge PDFs in selection order. Right-click for file info and conversions.
- Scroll vertically to read. Pinch or use Ctrl+wheel to zoom. Use the percentage button to fit, **Two pages** for spreads and **Pages** for thumbnails. A horizontal swipe to the right returns to the library when the page fits horizontally. Trackpad behavior depends on the driver.
- **Settings** controls the theme, Liquid Glass, single-click opening, swipe-back, sample files and auto-fade delay. The default delay is three seconds. Choose zero or pin the controls to keep them visible.
- **Ctrl+F** finds pages with selectable text. Drag over words in Select mode and use **Copy** or **Ctrl+C**. Image-only scans require OCR elsewhere.
- Rotate, move, delete, merge or split pages. For split, enter ranges such as `1-3,4,5-7` to create three separate PDFs. Use **Ctrl+Z** and **Ctrl+Y** for undo and redo.
- Choose Select (V), Highlight (H), Pen (P), Text (T), Signature or Eraser (E). Enter a label before clicking the page. A drawn signature is a visual annotation. Erase applies to marks added in the current session.
- **Form** handles basic AcroForm fields. Apply changes to preview them, then save before rearranging pages. New text and field appearances currently use ASCII. Complex nested forms, multi-select editing, XFA, passwords and certificate signing are unsupported.
- **Convert** exports a PDF page as PNG, JPEG or WebP, or all selectable text as TXT. Images can become PDF, PNG, JPEG or WebP. **Compress** compares the original and new sizes before saving a smaller copy.
- **Ctrl+S** updates the open PDF. **Ctrl+Shift+S** opens Save As. Success and error messages appear at the lower right.

## File safety

The editor checks for changes on disk and validates PDF output before replacing a file. Existing destinations receive a sibling `rustyView-backup-*.pdf` containing the complete previous file, including deleted pages. Keep this in mind when sharing folders. Use a copy for important documents. Reassembling pages can omit bookmarks, attachments, forms and metadata. The PDF engine rejects editing signed and protected PDFs. Split, conversion and compression copies require unused filenames. A failed split can leave completed parts on disk.

Recent paths and reading positions use the local `app.rustyview.reader/library.json` data file. Set `RUSTYVIEW_DATA` to use a separate library directory. Native settings are stored by eframe. Older WebView preferences do not migrate.

## Verification

Set `PDFIUM_LIBRARY` first, for example `$env:PDFIUM_LIBRARY = (Resolve-Path native/pdfium.dll).Path` in PowerShell or `export PDFIUM_LIBRARY="$PWD/native/libpdfium.so"` in a Linux shell.

```sh
cargo test --locked --workspace -- --include-ignored --test-threads=1
cargo clippy --locked -p rustyview --all-targets -- -D warnings
```

The [implementation notes](explain.md) cover rendering, motion and storage. The previous Tauri, browser and Android version is preserved locally on the `legacy-tauri` Git branch at `f869c27`.

The [sample files](samples) include original demo PDFs and local copies of [landscape](https://images.unsplash.com/photo-1470770841072-f978cf4d019e), [architecture](https://images.unsplash.com/photo-1487958449943-2429e8be8625), [hills](https://images.unsplash.com/photo-1470071459604-3b5ec3a7fe05) and [road](https://images.unsplash.com/photo-1500530855697-b586d89ba3ee) photography from Unsplash.
