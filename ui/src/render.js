import { native, nativeDocument, readImage } from "./api.js";

export async function openDocument(item) {
  if (item.pdf) {
    if (native) return nativeDocument(item);
    const { getDocument, GlobalWorkerOptions } = await import("pdfjs-dist");
    GlobalWorkerOptions.workerSrc = (
      await import("pdfjs-dist/build/pdf.worker.min.mjs?url")
    ).default;
    const pdf = await getDocument(
      item.file ? { data: await item.file.arrayBuffer() } : item.url,
    ).promise;
    return {
      count: pdf.numPages,
      bytes: () => pdf.getData(),
      async text(index) {
        const page = await pdf.getPage(index + 1);
        const viewport = page.getViewport({ scale: 1 });
        const { items } = await page.getTextContent();
        return items
          .filter((item) => item.str !== undefined)
          .map((item) => {
            const [a, b, , , x, y] = item.transform;
            const [left, base] = viewport.convertToViewportPoint(x, y);
            const angle =
              (viewport.rotation - (Math.atan2(b, a) * 180) / Math.PI + 360) %
              360;
            const radians = (angle * Math.PI) / 180;
            const h = item.height || Math.hypot(a, b);
            const w = item.width;
            const vertical = Math.abs(Math.sin(radians)) > 0.7;
            const bw = vertical ? h : w,
              bh = vertical ? w : h;
            return {
              text: item.str + (item.hasEOL ? "\n" : ""),
              angle,
              x:
                (left +
                  (Math.cos(radians) * w) / 2 +
                  Math.sin(radians) * h * 0.32 -
                  bw / 2) /
                viewport.width,
              y:
                (base +
                  (Math.sin(radians) * w) / 2 -
                  Math.cos(radians) * h * 0.32 -
                  bh / 2) /
                viewport.height,
              w: bw / viewport.width,
              h: bh / viewport.height,
            };
          });
      },
      close: () => pdf.destroy(),
      async draw(canvas, index, width, height) {
        const page = await pdf.getPage(index + 1);
        const size = page.getViewport({ scale: 1 });
        const viewport = page.getViewport({
          scale: scaleFor(size, width, height),
        });
        canvas.width = Math.max(1, Math.round(viewport.width));
        canvas.height = Math.max(1, Math.round(viewport.height));
        await page.render({ canvas, viewport }).promise;
        page.cleanup();
      },
    };
  }
  const image = await createImageBitmap(
    item.file ||
      (item.url
        ? await (await fetch(item.url)).blob()
        : await readImage(item.id)),
  );
  return {
    count: 1,
    close: () => image.close(),
    draw(canvas, index, width, height) {
      const scale = Math.min(1, scaleFor(image, width, height));
      canvas.width = Math.max(1, Math.round(image.width * scale));
      canvas.height = Math.max(1, Math.round(image.height * scale));
      canvas
        .getContext("2d")
        .drawImage(image, 0, 0, canvas.width, canvas.height);
    },
  };
}
function scaleFor(size, w, h) {
  return Math.min(
    w / size.width,
    h / size.height,
    4096 / Math.max(size.width, size.height),
  );
}
