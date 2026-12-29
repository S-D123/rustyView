pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O failure: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not initialize the rendering engine: {0}")]
    Engine(String),
    #[error("Document worker stopped")]
    WorkerStopped,
    #[error("Document is closed")]
    Closed,
    #[error("Could not open PDF: {0}")]
    Open(String),
    #[error("PDF requires a password")]
    PasswordRequired,
    #[error("Invalid PDF or no readable pages")]
    InvalidPdf,
    #[error("Page index {index} is out of range for {count} pages")]
    PageOutOfRange { index: u32, count: u32 },
    #[error("Page dimensions must be finite and positive")]
    InvalidPageSize,
    #[error("Scale must be finite and positive")]
    InvalidScale,
    #[error("Requested bitmap exceeds the rendering limit")]
    ImageTooLarge,
    #[error("Could not render page: {0}")]
    Render(String),
    #[error("Cannot extract text: {0}")]
    Text(String),
    #[error("Cannot save PDF: {0}")]
    Save(String),
}
