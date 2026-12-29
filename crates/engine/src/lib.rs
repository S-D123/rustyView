mod forms;
mod pages;
mod render;
mod save;
mod text;
mod worker;
pub use pages::PageRef;
use rustyview_core::{PageInfo, Result};
pub use save::Destination;
pub use text::TextRun;
pub use worker::{OpenDocument, PdfWorker};

#[derive(Debug)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
pub trait Renderer {
    fn page_count(&self) -> u32;
    fn page_info(&self, index: u32) -> Result<PageInfo>;
    fn render_page(&mut self, index: u32, scale: f32) -> Result<RgbaImage>;
}
