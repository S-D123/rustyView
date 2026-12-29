mod document;
mod error;

pub use document::{DocId, DocumentInfo, PageInfo, Position};
pub use error::{Error, Result};

pub type Point = [f32; 2];
#[derive(Clone, Debug)]
pub enum Annotation {
    Ink {
        points: Vec<Point>,
        rgba: [u8; 4],
        width: f32,
    },
    Highlight {
        bounds: [Point; 2],
        rgba: [u8; 4],
    },
    Text {
        origin: Point,
        text: String,
    },
}

#[derive(Clone, Debug)]
pub enum Edit {
    Add(u32, Annotation),
    Remove(u32, usize),
    RotateClockwise(u32),
    DeletePage(u32),
    Invert(u32),
}

#[derive(Default)]
pub struct History {
    applied: Vec<Edit>,
    undone: Vec<Edit>,
}
impl History {
    pub fn push(&mut self, edit: Edit) {
        self.undone.clear();
        self.applied.push(edit)
    }
    pub fn undo(&mut self) {
        if let Some(edit) = self.applied.pop() {
            self.undone.push(edit)
        }
    }
    pub fn redo(&mut self) {
        if let Some(edit) = self.undone.pop() {
            self.applied.push(edit)
        }
    }
    pub fn edits(&self) -> &[Edit] {
        &self.applied
    }
}
#[test]
fn new_edit_discards_redo() {
    let mut h = History::default();
    h.push(Edit::Invert(0));
    h.undo();
    h.redo();
    assert_eq!(h.edits().len(), 1);
    h.undo();
    h.push(Edit::RotateClockwise(1));
    h.redo();
    assert!(matches!(h.edits(), [Edit::RotateClockwise(1)]));
}
