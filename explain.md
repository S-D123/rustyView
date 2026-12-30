# Implementation notes

The Tauri app opens documents locally and renders PDFs through Rust. Sample covers are pre-rendered. The optional browser preview uses PDF.js.

## Interface and offline operation

JavaScript handles the WebView interface, gestures, editing history and calls into Rust. The browser preview also needs PDF.js and pdf-lib for document work. The desktop app uses Rust and PDFium for native PDF operations.

[Liquid Glass](ui/src/glass.jsx) loads React, the glass controls and their styles when the local setting is enabled. The controls delegate to the existing actions so keyboard shortcuts and buttons share the same logic. Disabling the setting restores the original controls. The build includes the [MIT-licensed components](ui/src/components/liquid-glass/LICENSE) from [bilalgursen/liquid-glass](https://github.com/bilalgursen/liquid-glass/tree/64e81488d06060c6e5d3a4625a25d8fcf31afc0b) for offline use.

[Notifications](ui/src/dom.js) use a lower-right stack or the glass toaster. Settings, file details, forms and unsaved changes still use dialogs. Desktop Save uses the original destination directly. Save As keeps the system picker and confirmation for an existing destination.

[Desktop folder scans](src-tauri/src/files.rs) resolve paths, stay inside the selected root and skip directories already visited. The save command accepts only the four defined operations. The release [content security policy](src-tauri/tauri.conf.json) restricts connections to the app and Tauri IPC and blocks embedded objects, frames, base URL changes and form submissions. These controls do not sandbox the native PDF decoder. Recovery copies retain the original contents on disk.

## Desktop launch and reading controls

`npm run tauri dev` starts Vite and opens the desktop app. [Tauri configuration](src-tauri/tauri.conf.json) starts the window maximized and sets a centered 1040 by 680 restore size. On Windows, `npm run tauri build -- --bundles nsis` embeds the production UI and creates an installer. Run `target/release/rustyview.exe` to open that build directly.

[The viewer](ui/src/viewer.js) displays one document at a time. Back and swipe-back share the same unsaved changes prompt. Leaving the document releases its page cache, form preview and source handles.

[The page strip](ui/src/pages.js) groups pages into rows of one or two. Scrolling tracks the row while clicks, search, edits and thumbnails use individual page indices. On Windows the [Tauri entry point](src-tauri/src/lib.rs) enables WebView2 pinch input. The viewer handles pinch events reported as Ctrl+wheel with a continuous scale factor around the pointer. Pressing Ctrl while using the wheel applies discrete zoom steps. Unmodified vertical wheel events scroll. A predominantly horizontal rightward swipe needs 100 pixels of accumulated motion with gaps under 200 ms and no horizontal overflow. Trackpad drivers can report gestures differently.

Settings stores the click, swipe and fade preferences locally. The timer button remembers the previous delay. Auto-fade slides the workspace into the toolbar area while keeping the page scale fixed. Wheel input restores the controls. The strip uses the rendered aspect ratio of the active page or pair to constrain horizontal scrolling. Search and markup keep the controls visible. [File info](ui/src/dom.js) uses library metadata and the source PDF count. From the library it opens a temporary document to count pages and closes it without updating recents.

Run `node tests/reader-smoke.js` with Chrome installed and `npm run dev` running. It simulates a Chromium pinch and checks scrolling, full-height reading, two-page selection, info and preferences.

## Native PDF milestones 1–3

1. **Core.** `DocumentInfo` carries a session ID, file name and page count. `PageInfo` describes the page in PDF points. Typed errors distinguish file access, invalid PDFs, passwords, page bounds, render limits and worker failures.
2. **Worker.** Start one `PdfWorker` with a trusted library path. Its dedicated thread loads PDFium and opens files for on-demand reads. An eight-slot queue serializes requests across open documents. Dropping an `OpenDocument` closes its native handle. Dropping the worker joins the thread. The process retains the first PDFium library binding across worker restarts.
3. **Rendering.** `Renderer::render_page(0, 1.0)` returns the first page as packed RGBA, one pixel per PDF point. Invalid scales and requests above 16,384 pixels per side or 16,777,216 total pixels fail before bitmap allocation. The [headless test](crates/engine/tests/pdfium.rs) checks page geometry, color channels, scaling, multiple documents, restart and error paths. The [PNG example](crates/engine/examples/render_first.rs) runs without the UI.

## Viewer milestones 4–6

4. **Tauri bridge.** [Native commands](src-tauri/src/viewer.rs) run blocking work away from the UI thread. The desktop picker grants access to selected paths. Samples and mobile PDFs arrive as bytes. The viewer opens a document once, requests pages by session ID and closes the handle on exit. A binary response carries RGBA pixels followed by width and height as little-endian 32-bit integers.
5. **Navigation.** [The page strip](ui/src/pages.js) renders visible pages and nearby neighbors. The page number, scroll position and thumbnail rail stay in sync. The canvas cache reuses matching page sizes and evicts old offscreen entries above a 64 MiB target. Visible canvases may exceed the target. Closing the document releases its cache.
6. **Storage.** [The local library](crates/storage/src/lib.rs) records the most recent 100 documents, ordered by opening time. Desktop history uses canonical paths and atomic replacement of a JSON file. Only opening a document or changing pages updates history. Browser and mobile pickers provide files without reusable paths, so IndexedDB keeps local copies. Reading resumes at the last page.

The Ponytail review of milestones 1–6 found a cache issue. Entries that were visible when the cache exceeded its budget could remain after scrolling away. The strip now checks the budget again as pages leave the viewport. Mounted sheets also follow document order so dragging across pages selects text in reading order.

## Text, saving and page editing

7. **Search and copy.** [Text extraction](crates/engine/src/text.rs) runs on the PDFium thread and respects copy permissions. The engine groups glyphs into words and maps bounds through the page crop and rotation. [The viewer](ui/src/text.js) overlays selectable text, caches geometry for up to 12 pages and searches the edited page order. A new query cancels the previous search. Scans without text need OCR.
8. **Undo and redo.** The existing Rust history describes annotation edits. [Page edits](ui/src/edit.js) keep snapshots of the page order using references to open documents. Undo can restore removed pages without copying PDF bytes. A new edit clears redo. Saving reopens the output and starts a fresh history.
9. **Safe saves.** [Desktop commands](src-tauri/src/viewer.rs) use the original file grant or a native picker. The engine reopens the generated bytes, checks the count and reads every page's geometry. [Destination](crates/engine/src/save.rs) flushes a temporary sibling and checks file size and modification time before replacement. Existing files get a separate recovery copy. Windows switches PDFium's reader to that backup to release the original file lock. New files use a no-overwrite operation. Multiple split outputs commit independently, so a later failure can leave completed parts on disk.
10. **Page operations.** [Page assembly](crates/engine/src/pages.rs) validates page references and quarter turns. For rotation alone it edits a private copy of the full PDF. For deletion, reordering, merging and splitting it imports page runs into a new PDF. Text and graphics remain PDF content. Document-level features such as bookmarks, attachments and form behavior can be lost during imports. Native exports reject signed or protected sources.

Android uses the same native PDF export and stores the result in IndexedDB. Named copies survive recent-file cleanup, but clearing app data removes them. The optional browser preview uses PDF.js for reading. The editor loads pdf-lib on demand for PDF changes.

The [native round-trip test](crates/engine/tests/edit.rs) checks text, geometry, page order, rotation, original bytes and recovery copies. The [editing smoke test](tests/edit-smoke.js) covers clipboard, search, undo, redo, merge, split, reopening a download and mobile storage with a simulated native response.

## Markup, forms and release

**11 · Markup.** [The markup layer](ui/src/markup.js) maps pointer coordinates back through the displayed page transform. Each stroke, highlight or text box belongs to its page and travels with it during page moves. The page history supports undo and redo. [The PDF writer](ui/src/pdf-edit.js) emits Highlight, Ink and FreeText annotations with appearance streams so other readers can display them. A handwritten signature uses ink. Text preserves its original string and uses a rendered appearance for display. The eraser removes marks from the current editing session.

**12 · Forms.** [The engine](crates/engine/src/forms.rs) checks the PDFium catalog before loading the field editor. The shared editor reads AcroForm names, options and current values. It skips read-only fields and password inputs, and rejects XFA. Apply updates the preview using a temporary document. Saving writes the new field values and appearances. Pending field changes block page restructuring until saved because importing pages can discard the form catalog.

**13 · Compression.** [The desktop compressor](crates/compress/src/lib.rs) packs PDF objects and prunes unused ones. It handles ordinary 8-bit RGB and grayscale JPEGs, including ASCII85-wrapped data. Small and Balanced also accept raw and Flate-compressed image data with bounded decoding. Images with masks, custom decoding or unsupported color spaces stay untouched. Small caps the long edge at 1,050 pixels with JPEG quality 38, Balanced uses 1,680 and 65, and High quality uses 4,096 and 92. The browser and mobile paths re-encode supported RGB JPEGs with the canvas encoder. The size preview measures the candidate bytes, and Save copy uses that candidate. Compression never requires overwriting the open file.

Edited desktop PDFs cross the Tauri bridge as binary data. Rust reopens them with PDFium and checks the page count and dimensions before using the existing temporary-file and recovery-copy path.

**14. Conversion.** [Convert](ui/src/convert.js) uses the document renderer for PNG, JPEG and WebP export, the text layer for plain text, and pdf-lib for image-to-PDF conversion. On desktop the native picker chooses a new file and a temporary sibling is committed without overwriting an existing destination. The browser uses a local download.

**15 · Polish and release.** Settings stores the appearance preference locally. The viewer supports keyboard tool selection, safe-area insets and a horizontally scrollable tool row on small screens. [The shared Tauri entry point](src-tauri/src/lib.rs) handles desktop and mobile startup. Windows targets NSIS and MSI. Linux targets deb, RPM and AppImage. The iOS layout has browser coverage only. A native iOS build still needs Xcode and a compatible signed PDFium library.

The [markup smoke test](tests/markup-smoke.js) generates a PDF, exercises four field types and all four kinds of markup, checks the saved dictionaries and measures a compressed copy. The native integration test then compresses the generated PDF in Rust, saves it and checks PDFium's rendered pixels and form detection.

## Where to build next

1. **Library storage.** Persist bookmarks and authorized folder references. Android needs a document provider adapter for external saves.
2. **Page sync.** Bind one provider to each authenticated account. Pick the latest valid position for the requested revision, fetch that page first and verify its hash. Fetch subsequent pages, then earlier ones. Each page payload must include required fonts and shared resources. Reject stale manifest updates and preserve conflicting revisions. The provider, network transfer and account service are still unimplemented.

Sharing is reserved for a future native share sheet. There is no hosted sharing service.
