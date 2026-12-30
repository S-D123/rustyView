import { FileOutput } from "lucide";
import { $, button, dialog, load, message, notify } from "./dom.js";
import { saveConversion } from "./api.js";

async function encode(doc, format, page) {
  if (format === "txt") {
    const parts = [];
    for (let i = 0; i < doc.count; i++) {
      const runs = await doc.text(i);
      parts.push(runs.map((r) => r.text).join(" "));
    }
    if (!parts.some((s) => s.trim()))
      throw Error("No selectable text was found. Scans need OCR.");
    return new Blob([parts.join("\n\n")], { type: "text/plain" });
  }
  const canvas = document.createElement("canvas");
  await doc.draw(canvas, page, 4096, 4096);
  if (format === "jpg") {
    const ctx = canvas.getContext("2d");
    ctx.globalCompositeOperation = "destination-over";
    ctx.fillStyle = "white";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
  }
  const mime =
    "image/" + (format === "jpg" ? "jpeg" : format === "pdf" ? "png" : format);
  const blob = await new Promise((resolve) =>
    canvas.toBlob(resolve, mime, 0.92),
  );
  if (blob?.type !== mime) throw Error("This device cannot encode " + mime);
  if (format !== "pdf") return blob;
  const { PDFDocument } = await import("pdf-lib");
  const pdf = await PDFDocument.create();
  const image = await pdf.embedPng(await blob.arrayBuffer());
  pdf.addPage([image.width, image.height]).drawImage(image);
  return new Blob([await pdf.save()], { type: "application/pdf" });
}

export function convert(item) {
  message("Convert", item.name, FileOutput);
  const format = document.createElement("select"),
    page = document.createElement("input"),
    report = document.createElement("output");
  format.setAttribute("aria-label", "Output format");
  page.type = "number";
  page.min = page.value = "1";
  page.required = true;
  page.setAttribute("aria-label", "Page");
  const formats = item.pdf
    ? ["png", "jpg", "webp", "txt"]
    : ["pdf", "png", "jpg", "webp"];
  const names = {
    png: "PNG",
    jpg: "JPEG",
    webp: "WebP",
    txt: "Plain text",
    pdf: "PDF",
  };
  for (const f of formats)
    if (!item.name.toLowerCase().endsWith("." + f))
      format.add(new Option(names[f], f));
  const submit = button("Save copy", FileOutput, async () => {
    if (!page.hidden && !page.reportValidity()) return;
    submit.disabled = format.disabled = page.disabled = true;
    report.textContent = "Converting...";
    let doc;
    try {
      doc = await load(item);
      const n = page.valueAsNumber;
      if (!page.hidden && n > doc.count)
        throw Error("Choose a page from 1 to " + doc.count + ".");
      const blob = await encode(doc, format.value, n - 1);
      if (!submit.isConnected || !dialog.open) return;
      const stem =
        item.name.replace(/\.[^.]+$/, "") + (page.hidden ? "" : "-page-" + n);
      if (await saveConversion(blob, stem, format.value)) {
        if (submit.isConnected) dialog.close();
        notify(
          "Converted",
          item.name + " to " + names[format.value],
          "success",
        );
      } else report.textContent = "";
    } catch (e) {
      report.textContent = String(e);
    } finally {
      doc?.close();
      submit.disabled = format.disabled = page.disabled = false;
    }
  });
  submit.className = "primary";
  const label = document.createElement("label");
  label.append("Page", page);
  format.onchange = () => {
    label.hidden = page.hidden = !item.pdf || format.value === "txt";
    report.textContent =
      format.value === "txt"
        ? "All pages with selectable text"
        : "Images up to 4,096 pixels per side";
  };
  format.onchange();
  $("#detail").append(format, label, report, submit);
}
