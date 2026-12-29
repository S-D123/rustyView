use rustyview_core::{Error, PageInfo};
use rustyview_engine::{PdfWorker, Renderer};
use std::{env, path::Path};

#[test]
fn missing_library_is_an_error() {
    assert!(matches!(
        PdfWorker::start("missing/pdfium"),
        Err(Error::Engine(_))
    ));
}

#[test]
#[ignore = "requires PDFIUM_LIBRARY pointing to a native PDFium build"]
fn real_pdf_without_ui() {
    let library = env::var_os("PDFIUM_LIBRARY").expect("set PDFIUM_LIBRARY");
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/public/samples");
    let path = samples.join("Design Systems.pdf");
    {
        let worker = PdfWorker::start(&library).unwrap();
        assert!(matches!(PdfWorker::start(&library), Err(Error::Engine(_))));
        assert!(matches!(
            worker.open(samples.join("missing.pdf")),
            Err(Error::Io(_))
        ));
        assert!(matches!(
            worker.open(samples.join("Design Systems.pdf.webp")),
            Err(Error::InvalidPdf)
        ));
        let mut doc = worker.open(&path).unwrap();
        assert_eq!(doc.page_count(), 4);
        assert_eq!(doc.info().name, "Design Systems.pdf");
        assert_eq!(
            doc.page_info(0).unwrap(),
            PageInfo::new(420., 560.).unwrap()
        );
        assert!(matches!(
            doc.page_info(u32::MAX),
            Err(Error::PageOutOfRange { .. })
        ));
        assert!(matches!(
            doc.render_page(4, 1.),
            Err(Error::PageOutOfRange { .. })
        ));
        assert!(matches!(
            doc.render_page(0, f32::NAN),
            Err(Error::InvalidScale)
        ));
        assert!(matches!(
            doc.render_page(0, 100.),
            Err(Error::ImageTooLarge)
        ));
        let mut other = worker.open(samples.join("Annual Report.pdf")).unwrap();
        assert_ne!(doc.info().id, other.info().id);
        let image = doc.render_page(0, 1.).unwrap();
        assert_eq!((image.width, image.height), (420, 560));
        assert_eq!(image.pixels.len(), 420 * 560 * 4);
        // Red-orange cover shapes catch swapped red and blue channels and blank renders.
        assert!(
            image
                .pixels
                .chunks_exact(4)
                .filter(|p| p[0] > 240 && p[1] < 100 && p[2] < 60 && p[3] == 255)
                .count()
                > 10000
        );
        assert_ne!(image.pixels, other.render_page(0, 1.).unwrap().pixels);
        drop(other);
        let half = doc.render_page(1, 0.5).unwrap();
        assert_eq!((half.width, half.height), (210, 280));
    }
    let restarted = PdfWorker::start(library).unwrap();
    assert_eq!(restarted.open(path).unwrap().page_count(), 4);
}
