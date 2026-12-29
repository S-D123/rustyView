use rustyview_core::{DocId, Position};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs::File, io, path::Path};
use tempfile::NamedTempFile;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Recent {
    pub id: DocId,
    pub opened: u64,
    pub position: Position,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Library {
    pub recent: Vec<Recent>,
    pub bookmarks: HashMap<DocId, Vec<u32>>,
}
impl Library {
    pub fn load(path: &Path) -> io::Result<Self> {
        match File::open(path) {
            Ok(file) => Ok(serde_json::from_reader(file)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn remember(&mut self, path: &Path, item: Recent) -> io::Result<()> {
        if !(0.0..=1.0).contains(&item.position.offset) || item.id.0.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid reading position",
            ));
        }
        let mut next = self.clone();
        next.recent.retain(|entry| entry.id != item.id);
        next.recent.insert(0, item);
        next.recent.truncate(100);
        let mut file = NamedTempFile::new_in(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        serde_json::to_writer(&mut file, &next)?;
        file.as_file().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        *self = next;
        Ok(())
    }
}

pub fn supported(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "pdf" | "jpg" | "jpeg" | "png" | "webp"
        )
    })
}

#[test]
fn reopen_restores_unique_recents_and_offset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.json");
    let mut db = Library::load(&path).unwrap();
    let item = |id: &str, page| Recent {
        id: DocId(id.into()),
        opened: 10,
        position: Position { page, offset: 0.25 },
    };
    for entry in [item("a", 0), item("b", 1), item("a", 2)] {
        db.remember(&path, entry).unwrap()
    }
    let mut bad = item("c", 3);
    bad.position.offset = f32::NAN;
    assert!(db.remember(&path, bad).is_err());
    assert!(db
        .remember(&dir.path().join("missing/test"), item("d", 1))
        .is_err());
    assert_eq!(
        Library::load(&path).unwrap().recent,
        [item("a", 2), item("b", 1)]
    );
    assert_eq!(db.recent.len(), 2);
    std::fs::write(&path, b"invalid").unwrap();
    assert!(Library::load(&path).is_err());
}
