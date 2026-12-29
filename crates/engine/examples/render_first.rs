use rustyview_engine::{PdfWorker, Renderer};
use std::{env, fs::File, io::BufWriter};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let (Some(input), Some(output), None) = (args.next(), args.next(), args.next()) else {
        return Err("Usage: render_first INPUT.pdf OUTPUT.png".into());
    };
    let worker = PdfWorker::start(
        env::var_os("PDFIUM_LIBRARY")
            .ok_or("Set PDFIUM_LIBRARY to the native PDFium library file")?,
    )?;
    let mut doc = worker.open(input)?;
    let image = doc.render_page(0, 1.)?;
    let file = File::create_new(output)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width, image.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.pixels)?;
    writer.finish()?;
    println!(
        "{}: page 1 of {}, {} x {} RGBA",
        doc.info().name,
        doc.page_count(),
        image.width,
        image.height
    );
    Ok(())
}
