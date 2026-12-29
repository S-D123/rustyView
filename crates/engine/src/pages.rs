use crate::{worker::State, OpenDocument};
use pdfium_render::prelude::{
    PdfPageRenderRotation as Rotation, PdfSecurityHandlerRevision, PdfiumError,
};
use rustyview_core::{DocId, Error, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct PageRef {
    pub source: DocId,
    pub index: u32,
    /// Additional clockwise quarter turns.
    pub turns: u8,
}

fn failed(error: PdfiumError) -> Error {
    Error::Save(error.to_string())
}

impl OpenDocument {
    /// Assemble from live source handles without mutating the documents used for undo.
    pub fn export(&self, pages: Vec<PageRef>) -> Result<Vec<u8>> {
        self.worker.call(move |state| assemble(state, &pages))
    }
}

fn assemble(state: &State<'_>, pages: &[PageRef]) -> Result<Vec<u8>> {
    if pages.is_empty() || pages.len() > i32::MAX as usize {
        return Err(Error::Save("Invalid page count".into()));
    }
    let mut output = state.engine.create_new_pdf().map_err(failed)?;
    let mut start = 0;
    while start < pages.len() {
        let source = &pages[start].source;
        let doc = state.documents.get(source).ok_or(Error::Closed)?;
        if !matches!(
            doc.permissions().security_handler_revision(),
            Ok(PdfSecurityHandlerRevision::Unprotected)
        ) || !doc.signatures().is_empty()
        {
            return Err(Error::Save(
                "Signed or protected PDFs cannot be rearranged".into(),
            ));
        }
        let count = doc.pages().len() as u32;
        let mut indices = Vec::new();
        for page in pages[start..].iter().take_while(|p| &p.source == source) {
            if page.index >= count {
                return Err(Error::PageOutOfRange {
                    index: page.index,
                    count,
                });
            }
            if page.turns > 3 {
                return Err(Error::Save("Invalid rotation".into()));
            }
            indices.push((page.index + 1).to_string());
        }
        if start == 0
            && indices.len() == pages.len()
            && pages.len() == count as usize
            && pages.iter().enumerate().all(|(i, p)| p.index as usize == i)
        {
            // Retain the catalog for rotation-only edits without changing the live document.
            output = state
                .engine
                .load_pdf_from_byte_vec(doc.save_to_bytes().map_err(failed)?, None)
                .map_err(failed)?;
            break;
        }
        // One import per source run lets PDFium share fonts and images across its pages.
        output
            .pages_mut()
            .copy_pages_from_document(doc, &indices.join(","), start as i32)
            .map_err(failed)?;
        start += indices.len();
    }
    let rotations = [
        Rotation::None,
        Rotation::Degrees90,
        Rotation::Degrees180,
        Rotation::Degrees270,
    ];
    for (i, p) in pages.iter().enumerate().filter(|(_, p)| p.turns != 0) {
        let mut page = output.pages().get(i as i32).map_err(failed)?;
        let prior = page.rotation().map_err(failed)?.as_degrees() as usize / 90;
        page.set_rotation(rotations[(prior + p.turns as usize) % 4]);
    }
    let bytes = output.save_to_bytes().map_err(failed)?;
    drop(output);
    let check = state
        .engine
        .load_pdf_from_byte_slice(&bytes, None)
        .map_err(failed)?;
    if check.pages().len() as usize != pages.len() {
        return Err(Error::Save("Output page count mismatch".into()));
    }
    for i in 0..check.pages().len() {
        crate::render::info(&check.pages().get(i).map_err(failed)?)?;
    }
    drop(check);
    Ok(bytes)
}
