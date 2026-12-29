use crate::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DocId(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentInfo {
    pub id: DocId,
    pub name: String,
    pub page_count: u32,
}

impl DocumentInfo {
    pub fn check_page(&self, index: u32) -> Result<()> {
        if index >= self.page_count {
            return Err(Error::PageOutOfRange {
                index,
                count: self.page_count,
            });
        }
        Ok(())
    }
}

/// Zero-based page and fractional distance from its top.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Position {
    pub page: u32,
    pub offset: f32,
}

/// Dimensions in PDF points, where 72 points equal one inch.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct PageInfo {
    pub width: f32,
    pub height: f32,
}

impl PageInfo {
    pub fn new(width: f32, height: f32) -> Result<Self> {
        if !width.is_finite() || !height.is_finite() || width <= 0. || height <= 0. {
            return Err(Error::InvalidPageSize);
        }
        Ok(Self { width, height })
    }
}

#[test]
fn rejects_invalid_page_sizes_and_indices() {
    for value in [0., -1., f32::INFINITY, f32::NAN] {
        assert!(PageInfo::new(value, 72.).is_err());
        assert!(PageInfo::new(72., value).is_err());
    }
    let doc = DocumentInfo {
        id: DocId("a".into()),
        name: "a.pdf".into(),
        page_count: 1,
    };
    assert!(doc.check_page(0).is_ok());
    assert!(matches!(
        doc.check_page(1),
        Err(Error::PageOutOfRange { index: 1, count: 1 })
    ));
}
