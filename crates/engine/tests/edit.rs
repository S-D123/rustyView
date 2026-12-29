use rustyview_engine::{Destination, OpenDocument, PageRef, PdfWorker, Renderer};
use std::{env, fs, path::Path};

#[test]
#[ignore = "requires PDFIUM_LIBRARY"]
fn page_operations_round_trip_without_touching_the_sources() {
    let worker = PdfWorker::start(env::var_os("PDFIUM_LIBRARY").unwrap()).unwrap();
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/public/samples");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("working.pdf");
    let original = fs::read(samples.join("Design Systems.pdf")).unwrap();
    fs::write(&path, &original).unwrap();
    let a = worker.open(&path).unwrap();
    let b = worker.open(samples.join("Studio Notes.pdf")).unwrap();
    assert!(!a.has_form().unwrap());
    let runs = a.text(0).unwrap();
    let design = runs.iter().find(|r| r.text.trim() == "Design").unwrap();
    assert!(
        design.x > 0.03 && design.x < 0.10 && design.y < 0.14 && design.w > 0.25 && design.h > 0.06,
        "{design:?}"
    );
    let page = |d: &OpenDocument, index, turns| PageRef {
        source: d.info().id.clone(),
        index,
        turns,
    };
    for invalid in [vec![], vec![page(&a, 4, 0)], vec![page(&a, 0, 4)]] {
        assert!(a.export(invalid).is_err());
    }
    let full = (0..4).map(|i| page(&a, i, u8::from(i == 2))).collect();
    let rotated = worker.open_bytes(a.export(full).unwrap()).unwrap();
    assert_eq!(rotated.page_info(2).unwrap().width, 560.);
    assert_eq!(a.page_info(2).unwrap().width, 420.);
    let plan = vec![page(&a, 2, 0), page(&a, 0, 1), page(&b, 0, 0)];
    let dest = Destination::new(path.clone()).unwrap();
    assert!(dest.save_prepared(&a, &original, 2).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    let backup = dest.save(&a, plan.clone()).unwrap().unwrap();
    assert_eq!(fs::read(backup).unwrap(), original);
    assert_eq!(a.page_count(), 4);
    let saved = worker.open(&path).unwrap();
    assert_eq!(saved.page_count(), 3);
    assert_eq!(saved.page_info(1).unwrap().width, 560.);
    let text = |doc: &OpenDocument, i| {
        doc.text(i)
            .unwrap()
            .into_iter()
            .map(|r| r.text)
            .collect::<String>()
    };
    assert_eq!(text(&saved, 0), text(&a, 2));
    // PDFium orders rotated lines in device space.
    for line in text(&a, 0).lines() {
        assert!(text(&saved, 1).contains(line))
    }
    let turned = saved.text(1).unwrap();
    let title = turned.iter().find(|r| r.text.trim() == "Design").unwrap();
    assert!(
        title.x > 0.8 && title.h > 0.25 && title.angle == 90,
        "{title:?}"
    );
    assert_eq!(text(&saved, 2), text(&b, 0));
    let split = dir.path().join("part.pdf");
    assert!(Destination::new(split.clone())
        .unwrap()
        .save(&a, plan[1..].to_vec())
        .unwrap()
        .is_none());
    let part = worker.open(&split).unwrap();
    assert_eq!(part.page_count(), 2);
    assert_eq!(text(&part, 1), text(&b, 0));
    assert_eq!(worker.open(&path).unwrap().page_count(), 3);
}
