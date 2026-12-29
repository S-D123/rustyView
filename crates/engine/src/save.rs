use crate::{OpenDocument, PageRef};
use rustyview_core::{Error, Result};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use tempfile::{Builder, NamedTempFile};

#[derive(Clone)]
pub struct Destination {
    path: PathBuf,
    stamp: Option<(u64, SystemTime)>,
}

fn stamp(path: &Path) -> Result<Option<(u64, SystemTime)>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some((m.len(), m.modified()?))),
        Ok(_) => Err(Error::Save("Choose a regular PDF file".into())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Destination {
    pub fn new(path: PathBuf) -> Result<Self> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
        {
            return Err(Error::Save("Choose a .pdf file".into()));
        }
        Ok(Self {
            stamp: stamp(&path)?,
            path,
        })
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    fn check(&self) -> Result<()> {
        if stamp(&self.path)? != self.stamp {
            return Err(Error::Save(
                "File changed on disk. Use Save As with another name.".into(),
            ));
        }
        Ok(())
    }
    pub fn save(&self, doc: &OpenDocument, pages: Vec<PageRef>) -> Result<Option<PathBuf>> {
        self.check()?;
        let bytes = doc.export(pages)?;
        self.commit(doc, &bytes)
    }

    pub fn save_prepared(
        &self,
        doc: &OpenDocument,
        bytes: &[u8],
        count: usize,
    ) -> Result<Option<PathBuf>> {
        self.check()?;
        let check = doc.worker.open_bytes(bytes.to_vec())?;
        if check.info().page_count as usize != count {
            return Err(Error::InvalidPdf);
        }
        for i in 0..check.info().page_count {
            crate::Renderer::page_info(&check, i)?;
        }
        drop(check);
        self.commit(doc, bytes)
    }

    fn commit(&self, doc: &OpenDocument, bytes: &[u8]) -> Result<Option<PathBuf>> {
        self.write(bytes, |backup| {
            // Windows cannot replace a file while PDFium has its lazy reader open.
            if cfg!(windows) && doc.source.as_deref() == Some(self.path()) {
                let id = doc.info().id.clone();
                let backup = backup.to_owned();
                doc.worker.call(move |state| {
                    let reader = state
                        .engine
                        .load_pdf_from_file(&backup, None)
                        .map_err(|e| Error::Save(e.to_string()))?;
                    state.documents.insert(id, reader);
                    Ok(())
                })?;
            }
            Ok(())
        })
    }
    fn write(
        &self,
        bytes: &[u8],
        redirect: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<Option<PathBuf>> {
        if !bytes.starts_with(b"%PDF-") || !bytes.trim_ascii_end().ends_with(b"%%EOF") {
            return Err(Error::InvalidPdf);
        }
        let dir = self.path.parent().ok_or(Error::InvalidPdf)?;
        let mut temp = NamedTempFile::new_in(dir)?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        self.check()?;
        if self.stamp.is_none() {
            temp.persist_noclobber(&self.path).map_err(|e| e.error)?;
            return Ok(None);
        }
        let mut original = File::open(&self.path)?;
        let permissions = original.metadata()?.permissions();
        if permissions.readonly() {
            return Err(Error::Save("Read-only PDF. Use Save As.".into()));
        }
        let mut backup = Builder::new()
            .prefix("rustyView-backup-")
            .suffix(".pdf")
            .tempfile_in(dir)?;
        io::copy(&mut original, backup.as_file_mut())?;
        backup.as_file().sync_all()?;
        drop(original);
        #[cfg(unix)]
        temp.as_file().set_permissions(permissions)?;
        self.check()?;
        let (_, recovery) = backup.keep().map_err(|e| e.error)?;
        redirect(&recovery)?;
        self.check()?;
        temp.persist(&self.path).map_err(|e| {
            Error::Save(format!(
                "Could not replace PDF (backup at {}): {}",
                recovery.display(),
                e.error
            ))
        })?;
        Ok(Some(recovery))
    }
}

#[test]
fn stale_or_incomplete_output_never_replaces_original() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.pdf");
    let new = Destination::new(path.clone()).unwrap();
    fs::write(&path, b"original").unwrap();
    assert!(new.write(b"%PDF-1.7\n%%EOF", |_| Ok(())).is_err());
    let existing = Destination::new(path.clone()).unwrap();
    assert!(existing.write(b"broken", |_| Ok(())).is_err());
    fs::write(&path, b"external changes").unwrap();
    assert!(existing.write(b"%PDF-1.7\n%%EOF", |_| Ok(())).is_err());
    assert_eq!(fs::read(path).unwrap(), b"external changes");
}
