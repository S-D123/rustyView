use rustyview_core::{DocId, Position};
use std::io::Result;

pub struct Manifest {
    pub document: DocId,
    pub revision: String,
    pub page_hashes: Vec<String>,
}
pub struct ReadingState {
    pub device: String,
    pub revision: String,
    pub position: Position,
    /// Monotonic sequence issued by the account service.
    pub sequence: u64,
}
// Each provider instance is scoped to one authenticated account.
pub trait Provider {
    fn manifest(&self, id: &DocId) -> Result<Manifest>;
    fn positions(&self, id: &DocId) -> Result<Vec<ReadingState>>;
    fn record(&self, id: &DocId, state: &ReadingState) -> Result<()>;
    fn fetch(&self, manifest: &Manifest, page: u32) -> Result<Vec<u8>>;
    fn upload(&self, manifest: &Manifest, page: u32, bytes: &[u8]) -> Result<()>;
    /// Reject stale writes so the caller can preserve both revisions.
    fn publish(&self, manifest: &Manifest, expected_revision: Option<&str>) -> Result<()>;
}
pub fn resume(manifest: &Manifest, states: &[ReadingState]) -> Position {
    states
        .iter()
        .filter(|s| {
            s.revision == manifest.revision
                && (s.position.page as usize) < manifest.page_hashes.len()
                && (0.0..=1.0).contains(&s.position.offset)
        })
        .max_by_key(|s| s.sequence)
        .map(|s| s.position)
        .unwrap_or(Position {
            page: 0,
            offset: 0.,
        })
}
pub fn transfer_order(count: u32, current: u32) -> impl Iterator<Item = u32> {
    let start = if current < count { current } else { 0 };
    (start..count).chain((0..start).rev())
}
#[test]
fn latest_matching_device_first() {
    let manifest = Manifest {
        document: DocId("d".into()),
        revision: "a".into(),
        page_hashes: vec![String::new(); 4],
    };
    let state = |sequence: u64, page, rev: &str| ReadingState {
        device: sequence.to_string(),
        revision: rev.into(),
        sequence,
        position: Position { page, offset: 0. },
    };
    let p = resume(
        &manifest,
        &[state(1, 0, "a"), state(3, 1, "b"), state(2, 2, "a")],
    );
    assert_eq!(transfer_order(4, p.page).collect::<Vec<_>>(), [2, 3, 1, 0]);
    assert_eq!(transfer_order(0, 5).count(), 0);
}
