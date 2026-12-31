# How rustyView works

## Native desktop app

[desktop/src/main.rs](desktop/src/main.rs) starts an eframe window, loads a trusted local PDFium library and restores the recent-file database. Rust owns the UI, file dialogs, event handling, clipboard commands, editing and export. The desktop build uses egui's Glow renderer. PDFium remains a separately distributed native C++ dependency. The app does not load a website or execute JavaScript or TypeScript.

The previous implementation lives on the local Git branch `legacy-tauri`. The active workspace supports desktop Windows and Linux. Browser preview, Android packaging, npm scripts and the Tauri installer workflow were retired together. The existing library format and Rust crates remain in use.

## Interface and motion

[Library](desktop/src/library.rs) lists recent files and scans selected folders. Paths are resolved inside the selected root. A worker loads thumbnails through bounded channels and requests a repaint when each preview arrives. The grid renders visible rows. Previews fade in and cards lift on hover.

[Glass](desktop/src/glass.rs) adapts the optical model from [ziuus/liquid-glass](https://github.com/ziuus/liquid-glass). The [spring integrator](desktop/src/spring.rs) comes from its glass-core animation module under the [MIT license](desktop/LICENSE-liquid-glass). Hover and press motion use damped springs with bounded time steps. Switches, dialogs, toolbars, the thumbnail rail and notifications use egui animation or elapsed time. Idle controls schedule their next transition.

Liquid Glass is optional and starts off. Rust generates a capsule lens for each button width and theme, bends samples of a tinted gradient at the bevel, offsets the RGB channels for dispersion and adds a directional highlight. egui caches the resulting textures. This implementation uses a generated backdrop. It does not capture the desktop, refract live PDF content or run the reference engine's full WGPU shader pipeline.

## Documents

[Viewer](desktop/src/viewer.rs) separates wheel movement from zoom events, clamps scrolling and draws visible pages. The page scale uses a fixed reference height as the controls hide. Two-page mode changes the number of columns. Text selection uses PDFium word bounds. Find returns matching pages. Rendering resolution is limited to 2048 pixels on the long side in the viewer. Exports use a separate render.

[Book](desktop/src/book.rs) keeps source handles and an editable list of page references. Each reference has an index, quarter turns and marks in normalized page coordinates. Undo and redo restore page plans. Form changes use a temporary document for the preview. The [engine](crates/engine/src/worker.rs) owns PDFium on one worker thread. The viewer waits for page renders, searches and document exports, so heavy files can briefly delay interaction.

[Output](desktop/src/output.rs) writes PDF annotation appearance streams, fills basic fields and encodes images. Image-to-PDF creates a single RGB page. The [compressor](crates/compress/src/lib.rs) repacks PDF objects and resamples eligible images. [Safe saves](crates/engine/src/save.rs) validate page geometry, check file size and modification time and flush a temporary sibling. Windows can redirect the source reader to a recovery copy before replacing its file. Backups remain on disk.

[Storage](crates/storage/src/lib.rs) maintains recent-file positions. Settings are serialized by eframe. [Sync](crates/sync/src/lib.rs) is a separate Rust model with no active cloud service.

## Tests

The desktop tests use a temporary library and sample PDF. They exercise egui pointer events, settings, rotate, save, scroll and zoom. Other tests reopen edited bytes with PDFium, compare rendering and backup contents, inspect form dictionaries, check image formats and reject invalid ranges. Run the [README verification commands](README.md#verification) with one test thread because PDFium is shared within a process.
