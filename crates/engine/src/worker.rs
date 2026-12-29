use crate::{render, Renderer, RgbaImage};
use pdfium_render::prelude::{PdfDocument, Pdfium, PdfiumError, PdfiumInternalError};
use rustyview_core::{DocId, DocumentInfo, Error, PageInfo, Result};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
};

pub(crate) struct State<'a> {
    pub engine: &'a Pdfium,
    pub documents: HashMap<DocId, PdfDocument<'a>>,
}

type Job = Box<dyn FnOnce(&mut State<'_>) + Send>;
#[derive(Clone)]
pub struct PdfWorker(Arc<Worker>);
struct Worker {
    queue: SyncSender<Option<Job>>,
    thread: Option<JoinHandle<()>>,
}

pub struct OpenDocument {
    pub(crate) worker: PdfWorker,
    pub(crate) source: Option<PathBuf>,
    info: DocumentInfo,
    can_copy: bool,
}

impl PdfWorker {
    /// Pass a trusted native library path. Share one worker across documents.
    pub fn start(library: impl AsRef<Path>) -> Result<Self> {
        let library = library.as_ref();
        #[cfg(target_os = "android")]
        let library = library.to_owned();
        #[cfg(not(target_os = "android"))]
        let library = library
            .canonicalize()
            .map_err(|e| Error::Engine(format!("{}: {e}", library.display())))?;
        let (queue, jobs) = sync_channel::<Option<Job>>(8);
        let (ready, status) = sync_channel(1);
        let thread = thread::Builder::new()
            .name("pdfium".into())
            .spawn(move || {
                // pdfium-render retains its first binding for the lifetime of the process.
                static BOUND: Mutex<Option<PathBuf>> = Mutex::new(None);
                let mut binding = match BOUND.try_lock() {
                    Ok(lock) => lock,
                    Err(_) => {
                        let _ = ready.send(Err(Error::Engine("PDFium worker unavailable".into())));
                        return;
                    }
                };
                let engine = match bind(library, &mut binding) {
                    Ok(engine) => engine,
                    Err(e) => {
                        drop(binding);
                        let _ = ready.send(Err(e));
                        return;
                    }
                };
                let mut state = State {
                    engine: &engine,
                    documents: HashMap::new(),
                };
                if ready.send(Ok(())).is_err() {
                    return;
                }
                while let Ok(Some(job)) = jobs.recv() {
                    job(&mut state)
                }
            })?;
        status.recv().map_err(|_| Error::WorkerStopped)??;
        Ok(Self(Arc::new(Worker {
            queue,
            thread: Some(thread),
        })))
    }

    pub(crate) fn call<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut State<'_>) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (tx, rx) = sync_channel(1);
        self.0
            .queue
            .send(Some(Box::new(move |state| {
                let _ = tx.send(run(state));
            })))
            .map_err(|_| Error::WorkerStopped)?;
        rx.recv().map_err(|_| Error::WorkerStopped)?
    }

    pub fn open(&self, path: impl AsRef<Path>) -> Result<OpenDocument> {
        let path = path.as_ref().to_owned();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let source = path.clone();
        let mut doc = self.load(name, move |engine| engine.load_pdf_from_file(&path, None))?;
        doc.source = Some(source);
        Ok(doc)
    }

    pub fn open_bytes(&self, bytes: Vec<u8>) -> Result<OpenDocument> {
        self.load("document.pdf".into(), move |engine| {
            engine.load_pdf_from_byte_vec(bytes, None)
        })
    }

    fn load(
        &self,
        name: String,
        open: impl FnOnce(&Pdfium) -> std::result::Result<PdfDocument<'_>, PdfiumError> + Send + 'static,
    ) -> Result<OpenDocument> {
        let (info, can_copy) = self.call(move |state| {
            let doc = open(state.engine).map_err(open_error)?;
            let can_copy = doc
                .permissions()
                .can_extract_text_and_graphics()
                .unwrap_or(false);
            let count = doc.pages().len();
            if count <= 0 {
                return Err(Error::InvalidPdf);
            }
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let id = DocId(format!("pdf:{}", NEXT.fetch_add(1, Ordering::Relaxed)));
            state.documents.insert(id.clone(), doc);
            Ok((
                DocumentInfo {
                    id,
                    name,
                    page_count: count as u32,
                },
                can_copy,
            ))
        })?;
        Ok(OpenDocument {
            worker: self.clone(),
            source: None,
            info,
            can_copy,
        })
    }
}

fn bind(path: PathBuf, bound: &mut Option<PathBuf>) -> Result<Pdfium> {
    if let Some(previous) = bound {
        if *previous != path {
            return Err(Error::Engine(
                "A different library was already loaded".into(),
            ));
        }
        return Ok(Pdfium::default());
    }
    let bindings = Pdfium::bind_to_library(&path).map_err(|e| Error::Engine(e.to_string()))?;
    let engine = Pdfium::new(bindings);
    *bound = Some(path);
    Ok(engine)
}

fn open_error(e: PdfiumError) -> Error {
    match e {
        PdfiumError::IoError(e) => Error::Io(e),
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            Error::PasswordRequired
        }
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError) => {
            Error::InvalidPdf
        }
        _ => Error::Open(e.to_string()),
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.queue.send(None);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl OpenDocument {
    pub fn text(&self, index: u32) -> Result<Vec<crate::TextRun>> {
        if !self.can_copy {
            return Err(Error::Text("Copying is restricted by this document".into()));
        }
        self.with_page(index, crate::text::extract)
    }
    pub fn info(&self) -> &DocumentInfo {
        &self.info
    }

    fn with_page<T: Send + 'static>(
        &self,
        index: u32,
        run: impl FnOnce(&pdfium_render::prelude::PdfPage<'_>) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.info.check_page(index)?;
        let id = self.info.id.clone();
        self.worker.call(move |state| {
            let doc = state.documents.get(&id).ok_or(Error::Closed)?;
            let page = doc
                .pages()
                .get(index as i32)
                .map_err(|e| Error::Render(e.to_string()))?;
            run(&page)
        })
    }
}

impl Renderer for OpenDocument {
    fn page_count(&self) -> u32 {
        self.info.page_count
    }
    fn page_info(&self, index: u32) -> Result<PageInfo> {
        self.with_page(index, render::info)
    }
    fn render_page(&mut self, index: u32, scale: f32) -> Result<RgbaImage> {
        self.with_page(index, move |page| render::render_page(page, scale))
    }
}

impl Drop for OpenDocument {
    fn drop(&mut self) {
        let id = self.info.id.clone();
        let _ = self.worker.call(move |state| {
            state.documents.remove(&id);
            Ok(())
        });
    }
}

#[test]
#[ignore = "requires PDFIUM_LIBRARY pointing to a native PDFium build"]
fn pages_and_documents_stay_on_the_worker() {
    let worker = PdfWorker::start(std::env::var_os("PDFIUM_LIBRARY").unwrap()).unwrap();
    let owner = worker.call(|_| Ok(thread::current().id())).unwrap();
    assert_ne!(owner, thread::current().id());
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/public/samples/Design Systems.pdf");
    let doc = worker.open(path).unwrap();
    assert_eq!(
        doc.with_page(0, |_| Ok(thread::current().id())).unwrap(),
        owner
    );
    drop(doc);
    assert!(worker.call(|state| Ok(state.documents.is_empty())).unwrap());
}
