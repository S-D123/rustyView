use crate::OpenDocument;
use rustyview_core::{Error, Result};

impl OpenDocument {
    /// Let PDFium check the catalog before loading the interactive field editor.
    pub fn has_form(&self) -> Result<bool> {
        let id = self.info().id.clone();
        self.worker.call(move |state| {
            let doc = state.documents.get(&id).ok_or(Error::Closed)?;
            Ok(doc.form().is_some())
        })
    }
}
