# rustyView

A local PDF reader and editor built with Rust and Tauri 2. Organize pages, mark up documents, fill forms and compress PDFs without uploading them.

![rustyView library with PDF and image previews](docs/library.png)

## Run the desktop app locally

Install stable Rust, Node.js 22.12+, npm and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform. Windows uses WebView2. Linux needs WebKitGTK. Prepare [PDFium](#render-a-pdf-from-rust) first. From the repository root, place the architecture-matched library and its license notices in `src-tauri/native/`.

On Windows, after the PDFium setup below, run these commands once.

```powershell
Copy-Item $env:PDFIUM_LIBRARY src-tauri/native/pdfium.dll
Copy-Item target/pdfium/pypdfium2-5.16.1.dist-info/licenses src-tauri/native/ -Recurse
```

On Linux, copy the library to `src-tauri/native/libpdfium.so` and include the corresponding license notices. These platform files are ignored by Git.

```sh
npm ci
npm run tauri dev
```

The desktop window opens maximized. Use the Windows restore button for a centered 1040 by 680 window.

To make a Windows installer, run `npm run tauri build -- --bundles nsis`. The build finishes without launching the app. Run the setup executable under `target/release/bundle/nsis/` to install it, or open `target/release/rustyview.exe` directly.

Run `npm run tauri build -- --no-bundle` for an offline build with the UI embedded. Launch `target/release/rustyview.exe` on Windows or `target/release/rustyview` on Linux. Keep the adjacent `native/` folder and any generated runtime DLLs beside the executable. No development server is needed to run the release.

## Browser preview

Use Node.js 22.12+ and npm. From the repository root, run

```sh
npm ci
npm run dev
```

Open [localhost:1420](http://localhost:1420). This optional UI preview uses PDF.js. The Tauri app uses Rust and PDFium.

## Appearance and notifications

**Settings > Liquid Glass** is off by default. Turn it on for refractive controls in the library, viewer and settings. The choice stays on this device and works with light and dark themes. The effect uses WebGL and may need graphics acceleration. Turn it off to return to the original controls.

Save, export and error notices appear in the lower right and disappear automatically. The file picker and prompts that need a decision stay interactive.

## Reading locally

- **Open file** accepts PDFs, JPEG, PNG and WebP. Use **+** beside Folders to scan a directory through the system picker where supported.
- Click a card or press Enter to open it. Select several files in **Open file** to add them to the library. Use the checkboxes for bulk actions.
- **Back** or Escape returns to the library and closes the document. If the PDF has unsaved edits, choose Save, Discard edits or close the prompt to stay in the viewer.
- For **File info**, use the info button in the viewer, select one library file, or open its right-click menu. The dialog shows the saved file's name, type, size, PDF page count, folder and available creation and modification dates.
- Use the book icon for **Two-page view**. Pages appear in pairs starting with 1 and 2. Click a page to target it for edits. The arrows, page number and thumbnails still select individual pages.
- Slide two fingers to scroll. Pinch or use Ctrl+wheel to zoom from 25% to 400%. Click the percentage or press Ctrl+0 to fit. Swipe right with two fingers at fit size or below to return to the library. Zoomed pages pan only as far as their edges.
- In **Settings**, turn off single-click opening to require a double-click, or disable swipe-back independently. Use the timer button in the viewer header to toggle **Auto-fade**. After 3 seconds of inactivity, the toolbar space becomes available for reading without changing the page scale. Scroll, move the pointer, tap or press a key to reveal controls. Set the delay in Settings or enter **0** to keep controls visible.
- Recent keeps the last 100 opened documents and their last-read pages. On desktop, the app stores paths and page numbers in `library.json` in its local data directory. On Windows this is `%LOCALAPPDATA%\app.rustyview.reader`. Moving a file requires picking it again. Folder scans last for the session.
- Android and the browser preview retain opened files locally in IndexedDB, subject to storage limits. No files are uploaded. Hide the bundled samples from Settings.

<details>
<summary>Viewer preview</summary>

![Document viewer with markup toolbar and floating page controls](docs/view.png)

<img src="docs/phone-dark.png" width="300" alt="Dark mode on a narrow phone screen">
</details>

## Find text and edit pages

| Action | How to use it |
| --- | --- |
| Find | Press **Ctrl+F** and enter a phrase. **Enter** and **Shift+Enter** cycle through matches. **Esc** closes search. |
| Copy | Drag across text and press **Ctrl+C** or click **Copy selection**. Image-only scans need OCR, which is outside the current reader. |
| Organize | Navigate to the page, then rotate clockwise, move it to a numbered position or delete it. At least one page must remain. Invert affects the display only. |
| Merge | Check PDFs in the library in the desired order and choose **Merge**, or append PDFs from the viewer. Review the thumbnail rail before saving. |
| Split | Choose **Split or extract pages**. Enter `1,3-5` for one PDF or `1-2; 3,5-6` for two. Numbers refer to the current edited order. Multiple outputs use numbered filenames in a chosen desktop folder. |
| Undo and redo | Use **Ctrl+Z** and **Ctrl+Y** or **Ctrl+Shift+Z** before saving. |
| Save | **Ctrl+S** saves edits. **Ctrl+Shift+S** opens **Save As**. Saving opens the result with a fresh history. Splitting leaves the current edits open. |

## Convert a file

Select a single library file and choose **Convert** from its action bar or right-click menu. Choose the format and use **Save copy**. On desktop, choose a new name to avoid overwriting an existing file.

| Source | Output |
| --- | --- |
| PDF | PNG, JPEG or WebP of a numbered page, or plain text from all pages with selectable text |
| PNG, JPEG or WebP | A single-page PDF or another supported image format |

Images are limited to 4,096 pixels on the longest side. JPEG uses a white background for transparent areas. Plain text export does not run OCR or preserve the page layout.

## Markup, forms and compression

| Tool | How to use it |
| --- | --- |
| Highlight · **H** | Drag a translucent yellow rectangle over text or an image. |
| Pen · **P** | Choose a color and draw with a mouse, stylus or finger. |
| Text · **T** | Click where the text should start, type a line and choose **Insert**. |
| Signature · **S** | Sign directly on the page. This adds handwritten ink without a signing certificate. |
| Eraser · **E** | Click an unsaved mark to remove it. Use **V** to return to text selection and scrolling. |
| Fill form | Open the field list, edit the values, then choose **Apply** to preview them. Save before changing the page order, merging or splitting. |
| Compress PDF | Choose **Small**, **Balanced** or **High quality**. Review the before and after byte counts and select **Save copy**. The current document stays open. |

Markup and form edits support undo and redo. Saved annotations remain visible after reopening. The eraser works on the current editing session. Form support covers editable AcroForm text, checkbox, radio, dropdown and list fields. XFA, password fields, certificate signing and scripted form calculations are unsupported. Form appearance generation can reject characters outside the supported font encoding.

Small trades image detail for size. High quality keeps losslessly encoded images intact. The desktop engine packs PDF objects and can shrink RGB and grayscale images, including many scans. It skips images with masks or custom color spaces. Already optimized files may shrink very little. If the result would be the same size or larger, **Save copy** stays disabled.

### Appearance and shortcuts

Choose **System**, **Light** or **Dark** in **Settings**. The preference is stored locally. Page colors stay unchanged unless you enable **Invert**. On narrow screens, swipe the tool row sideways.

| Shortcut | Action |
| --- | --- |
| Ctrl+O | Open a file from the library |
| Ctrl+G | Focus the page number |
| Ctrl+B | Toggle thumbnails |
| Ctrl+R | Rotate the current page clockwise |
| Esc | Close search, leave the active markup tool or return to the library |

The same shortcuts accept Command in place of Ctrl.

### Keeping the original safe

On Windows and Linux, **Save** updates the open local PDF without a second confirmation. **Save As** opens the system picker and asks before replacing an existing file. rustyView validates the output, writes a temporary file beside the destination and keeps the old file as `rustyView-backup-….pdf` in the same folder. The backup contains the entire original, including any deleted pages. Remove it when you no longer need it.

Use **Save As** for documents with bookmarks, attachments, metadata or interactive forms. Rebuilding a page list can omit these features. Rotation alone keeps the document catalog. The native editor refuses signed and protected PDFs. Search and copy rely on accessible embedded text.

Android saves local copies inside rustyView. **Save As** names a separate copy. Clearing app data removes those copies. The browser preview downloads exports and keeps a local recent entry.

## What works

| Area | Available | Planned |
| --- | --- | --- |
| Native engine | PDFium worker, rendering, text extraction, page assembly and validated writes | OCR |
| Library | Persistent recents, thumbnails, file search, sorting, type filters, grid/list, multi-select | Persistent folder access and refresh |
| Viewer | Continuous scrolling, thumbnails, zoom, cache, resume, inversion, search, selection and copy | Bookmarks |
| Editing | Rotate, delete, reorder, markup, drawn signatures, fill forms, undo and redo | Additional shapes |
| File actions | Merge, split, extract, compress, Save, Save As and format conversion | Native share sheet |
| Sync | Revision-aware resume rules and page transfer order in Rust | Account authentication, storage provider, page encoding and transfer |

Page edits stay in memory until you save. Planned toolbar actions show a notice.

## Render a PDF from Rust

The Rust engine runs independently of Tauri, Node and the browser. Set `PDFIUM_LIBRARY` to a trusted, architecture-matched PDFium library file. We tested PDFium build 8216 on Windows x64. The native binary is excluded from Git.

**Windows PowerShell** · If you need a DLL, the following installs a pinned wheel under the ignored `target` directory. Python only supplies the native library.

```powershell
python -m pip install --target target/pdfium --only-binary=:all: pypdfium2==5.16.1
$env:PDFIUM_LIBRARY = (Resolve-Path target/pdfium/pypdfium2_raw/pdfium.dll).Path
```

**Linux** · With a compatible shared library installed, set `export PDFIUM_LIBRARY=/absolute/path/to/libpdfium.so`.

**Test and render** · Run these commands in the same shell with stable Rust installed.

```sh
cargo test --locked -p rustyview-engine -- --include-ignored
cargo run --locked -p rustyview-engine --example render_first -- "ui/public/samples/Design Systems.pdf" target/page-1.png
```

The example writes page 1 as a 420 × 560 RGBA PNG. Choose a new output path on subsequent runs. Existing files are protected from overwrites.

## Build installers

Prepare the matching PDFium library and notices before building. Run these commands on the corresponding host with the Tauri prerequisites installed.

| Host | Command | Output under `target/release/bundle/` |
| --- | --- | --- |
| Windows x64 | `npm run tauri build -- --bundles nsis,msi` | Setup EXE and MSI |
| Linux | `npm run tauri build -- --bundles deb,rpm,appimage` | Debian, RPM and AppImage packages |

The local Windows builds are unsigned. Linux bundles need validation on Linux. Only put the target platform's libraries in `src-tauri/native/` when bundling.

## Mobile development

Configure the SDK, NDK and Rust targets. Generate the platform project with `npm run tauri android init`. Supply Android PDFium builds under `src-tauri/gen/android/app/src/main/jniLibs/<ABI>/libpdfium.so` for each target ABI, then use `npm run tauri android dev`. Native folder permissions, packaging and device behavior still need validation.

The iOS layout accounts for safe areas, portrait and landscape. The shared entry point is [src-tauri/src/lib.rs](src-tauri/src/lib.rs). Building on macOS requires Xcode, the iOS Rust targets, `npm run tauri ios init` and a compatible signed `Frameworks/libpdfium.dylib` embedded in the app. No iOS binary has been verified.

## Architecture

| Path | Responsibility |
| --- | --- |
| [core](crates/core/src/lib.rs) | [Document and page types](crates/core/src/document.rs), [errors](crates/core/src/error.rs), annotations and replayable edit history |
| [engine](crates/engine/src/lib.rs) | [PDFium worker](crates/engine/src/worker.rs), [rendering](crates/engine/src/render.rs), [text](crates/engine/src/text.rs), [pages](crates/engine/src/pages.rs) and [safe writes](crates/engine/src/save.rs) |
| [storage](crates/storage/src/lib.rs) | Atomic local history, reading positions and file types |
| [sync](crates/sync/src/lib.rs) | Per-account provider contract, page manifests, revisions and reading positions |
| [compress](crates/compress/src/lib.rs) | Image recompression, stream compression and size checks |
| [src-tauri](src-tauri/src/lib.rs) | Native pickers, file grants, reading history and PDFium bridge |
| [ui/src](ui/src) | Library, viewer, rendering adapter and Tauri calls |

PDFium stays behind the [Renderer](crates/engine/src/lib.rs) trait. See [implementation notes](explain.md) for worker lifetime, rendering limits and the next integration step.

## Checks

```sh
cargo test                 # Rust checks that require no PDFium installation
cargo test --locked -- --include-ignored  # with PDFIUM_LIBRARY set
cargo check --workspace    # includes Tauri and platform dependencies
npm test                   # library rules, page order and split ranges
npm run build              # production UI
node tests/smoke.js        # with npm run dev running and Chrome installed
node tests/convert-smoke.js # verifies PDF, PNG, JPEG, WebP and plain text exports
node tests/glass-smoke.js  # toggle, reload, save notice and original controls
node tests/reader-smoke.js # gestures, two-page view, info and settings
node tests/edit-smoke.js   # same setup, verifies clipboard and exported PDFs
node tests/markup-smoke.js # generates target/fields.pdf and target/markup.pdf
cargo test --locked -p rustyview --lib -- --include-ignored --test-threads=1  # run after markup-smoke with PDFIUM_LIBRARY
```

The smoke test writes screenshots under `target/screens` and optionally accepts a local PDF path. The [sample directory](ui/public/samples) contains original demo PDFs and local copies of [landscape](https://images.unsplash.com/photo-1470770841072-f978cf4d019e), [architecture](https://images.unsplash.com/photo-1487958449943-2429e8be8625), [hills](https://images.unsplash.com/photo-1470071459604-3b5ec3a7fe05), [road](https://images.unsplash.com/photo-1500530855697-b586d89ba3ee), [mountain](https://images.unsplash.com/photo-1464822759023-fed622ff2c3b) and [studio](https://images.unsplash.com/photo-1497366754035-f200968a6e72) photography from Unsplash.
