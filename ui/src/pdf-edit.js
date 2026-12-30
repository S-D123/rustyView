import {
  PDFDocument,
  decodePDFRawStream,
  PDFName,
  PDFHexString,
  PDFString,
  PDFTextField,
  PDFCheckBox,
  PDFDropdown,
  PDFRadioGroup,
  PDFOptionList,
} from "pdf-lib";
import { $, dialog, message, notify, button } from "./dom.js";
import { Check } from "lucide";

function formOf(pdf) {
  if (pdf.catalog.lookup(PDFName.of("AcroForm"))?.has(PDFName.of("XFA")))
    throw Error("XFA forms are unsupported.");
  return pdf.getForm();
}
function fill(field, value) {
  if (field instanceof PDFTextField) field.setText(value);
  else if (field instanceof PDFCheckBox)
    value ? field.check() : field.uncheck();
  else if (!value.length) field.clear();
  else field.select(value);
}
export async function editFields(data, values, commit) {
  const pdf = await PDFDocument.load(data);
  const fields = formOf(pdf).getFields();
  const inputs = [];
  for (const field of fields) {
    if (field.isReadOnly()) continue;
    const name = field.getName();
    let input = document.createElement("input"),
      initial;
    if (field instanceof PDFTextField) {
      if (field.isPassword()) continue;
      if (field.isMultiline()) input = document.createElement("textarea");
      if (field.getMaxLength()) input.maxLength = field.getMaxLength();
      initial = field.getText() ?? "";
    } else if (field instanceof PDFCheckBox) {
      input.type = "checkbox";
      initial = field.isChecked();
    } else if (
      field instanceof PDFRadioGroup ||
      field instanceof PDFDropdown ||
      field instanceof PDFOptionList
    ) {
      input = document.createElement("select");
      input.multiple = !!field.isMultiselect?.();
      if (!input.multiple) input.add(new Option("Choose...", ""));
      for (const value of field.getOptions())
        input.add(new Option(value, value));
      initial = field.getSelected() ?? "";
      if (!input.multiple && Array.isArray(initial)) initial = initial[0] ?? "";
    } else continue;
    const value = values.get(name) ?? initial;
    if (input.type === "checkbox") input.checked = value;
    else if (input.multiple) {
      for (const o of input.options) o.selected = value.includes(o.value);
    } else input.value = value;
    const label = document.createElement("label");
    label.append(name, input);
    inputs.push({ name, input, label, field, initial });
  }
  if (!inputs.length)
    return notify("Fill form", "No editable fields were found.");
  message(
    "Fill form",
    "Apply changes, then save the PDF to keep the filled fields.",
  );
  const error = document.createElement("output");
  $("#detail").append(
    ...inputs.map((i) => i.label),
    error,
    button("Apply", Check, () => {
      const next = new Map();
      try {
        for (const { input, name, initial, field } of inputs) {
          const value =
            input.type === "checkbox"
              ? input.checked
              : input.multiple
                ? Array.from(input.selectedOptions, (o) => o.value)
                : input.value;
          if (JSON.stringify(initial) === JSON.stringify(value)) continue;
          fill(field, value);
          next.set(name, value);
        }
        pdf.getForm().updateFieldAppearances();
        commit(next);
        dialog.close();
      } catch (e) {
        error.textContent = e.message;
      }
    }),
  );
}

// Map the unturned sheet to the original PDF crop box. The page rotation also rotates its annotations.
async function annotate(pdf, page, mark, turns) {
  const { x, y, width: w, height: h } = page.getCropBox();
  const rot = (page.getRotation().angle - 90 * turns + 360) % 360;
  const point = ([u, v]) => {
    const a = u / 1000,
      b = v / mark.height;
    const [l, t] =
      rot === 90
        ? [b, a]
        : rot === 180
          ? [1 - a, b]
          : rot === 270
            ? [1 - b, 1 - a]
            : [a, 1 - b];
    return [x + l * w, y + t * h];
  };
  const ctx = pdf.context;
  const points = mark.points.map(point);
  const ink = mark.kind === "Pen" || mark.kind === "Signature";
  const highlight = mark.kind === "Highlight";
  const color = highlight
    ? [1, 0.86, 0]
    : mark.color
        .slice(1)
        .match(/../g)
        .map((c) => parseInt(c, 16) / 255);
  const size = (mark.size * (rot % 180 ? h : w)) / 1000;
  const annotation = {
    Type: "Annot",
    Subtype: ink ? "Ink" : highlight ? "Highlight" : "FreeText",
    C: color,
    F: 4,
    P: page.ref,
  };
  const resources = {};
  let path;
  if (ink) {
    annotation.InkList = [points.flat()];
    annotation.BS = { W: size };
    path =
      color.join(" ") +
      " RG " +
      size +
      " w 1 J 1 j " +
      points.map((p, i) => p.join(" ") + (i ? " l" : " m")).join(" ") +
      " S";
  } else if (highlight) {
    const [[a, b], [c, d]] = mark.points;
    const quad = [
      [Math.min(a, c), Math.min(b, d)],
      [Math.max(a, c), Math.min(b, d)],
      [Math.min(a, c), Math.max(b, d)],
      [Math.max(a, c), Math.max(b, d)],
    ].map(point);
    annotation.QuadPoints = quad.flat();
    annotation.CA = 0.42;
    resources.ExtGState = {
      G: { Type: "ExtGState", ca: 0.42, BM: "Multiply" },
    };
    path =
      "/G gs 1 0.86 0 rg " +
      [quad[0], quad[1], quad[3], quad[2]]
        .map((p, i) => p.join(" ") + (i ? " l" : " m"))
        .join(" ") +
      " h f";
  } else {
    const [a, b] = mark.points[0];
    const canvas = document.createElement("canvas");
    const paint = canvas.getContext("2d");
    paint.font = "84px sans-serif";
    canvas.width = Math.ceil(paint.measureText(mark.text).width) + 8;
    if (canvas.width > 16384) throw Error("Use a shorter text box.");
    canvas.height = 126;
    paint.font = "84px sans-serif";
    paint.fillStyle = mark.color;
    paint.fillText(mark.text, 0, 96);
    const image = await pdf.embedPng(canvas.toDataURL());
    resources.XObject = { Label: image.ref };
    const base = point([a, b + 10]),
      right = point([a + canvas.width / 3, b + 10]),
      top = point([a, b - 32]);
    points.push(base, right, top, point([a + canvas.width / 3, b - 32]));
    annotation.Contents = PDFHexString.fromText(mark.text);
    annotation.DA = PDFString.of("/Helv 12 Tf");
    path =
      [
        right[0] - base[0],
        right[1] - base[1],
        top[0] - base[0],
        top[1] - base[1],
        ...base,
      ].join(" ") + " cm /Label Do";
  }
  const rect = [Infinity, Infinity, -Infinity, -Infinity];
  const pad = ink ? size : 0;
  for (const [a, b] of points) {
    rect[0] = Math.min(rect[0], a - pad);
    rect[1] = Math.min(rect[1], b - pad);
    rect[2] = Math.max(rect[2], a + pad);
    rect[3] = Math.max(rect[3], b + pad);
  }
  const stream = ctx.flateStream(path, {
    Type: "XObject",
    Subtype: "Form",
    BBox: rect,
    Resources: resources,
  });
  page.node.addAnnot(
    ctx.register(
      ctx.obj({ ...annotation, Rect: rect, AP: { N: ctx.register(stream) } }),
    ),
  );
}
export async function applyEdits(data, group) {
  const pdf = await PDFDocument.load(data, { updateMetadata: false });
  const values = group[0].values;
  if (values?.size) {
    const form = formOf(pdf);
    for (const [name, value] of values) fill(form.getField(name), value);
    form.updateFieldAppearances();
  }
  for (const [i, page] of group.entries())
    for (const mark of page.marks || [])
      await annotate(pdf, pdf.getPage(i), mark, page.turns);
  return pdf.save({ updateFieldAppearances: false });
}

export async function compressPreview(data, preset) {
  const pdf = await PDFDocument.load(data, { updateMetadata: false });
  const [max, quality] = {
    Small: [1050, 0.38],
    Balanced: [1680, 0.65],
    "High quality": [4096, 0.92],
  }[preset];
  for (const [ref, obj] of pdf.context.enumerateIndirectObjects()) {
    const attr = (k) => String(obj.dict?.get?.(PDFName.of(k)));
    if (
      attr("Subtype") !== "/Image" ||
      ![
        "/DCTDecode",
        "[ /DCTDecode ]",
        "[ /ASCII85Decode /DCTDecode ]",
      ].includes(attr("Filter")) ||
      attr("ColorSpace") !== "/DeviceRGB" ||
      ["SMask", "Mask", "Decode", "DecodeParms"].some(
        (k) => attr(k) !== "undefined",
      )
    )
      continue;
    if (+attr("Width") * +attr("Height") > 32000000) continue;
    const bytes = attr("Filter").includes("ASCII85Decode")
      ? decodePDFRawStream(
          pdf.context.stream(obj.contents, { Filter: "ASCII85Decode" }),
        ).decode()
      : obj.contents;
    const image = await createImageBitmap(
      new Blob([bytes], { type: "image/jpeg" }),
    );
    const canvas = document.createElement("canvas"),
      scale = Math.min(1, max / Math.max(image.width, image.height));
    canvas.width = Math.max(1, Math.round(image.width * scale));
    canvas.height = Math.max(1, Math.round(image.height * scale));
    canvas.getContext("2d").drawImage(image, 0, 0, canvas.width, canvas.height);
    image.close();
    const blob = await new Promise((resolve) =>
      canvas.toBlob(resolve, "image/jpeg", quality),
    );
    if (!blob || blob.type !== "image/jpeg" || blob.size >= obj.contents.length)
      continue;
    const replacement = pdf.context.stream(
      new Uint8Array(await blob.arrayBuffer()),
      {
        Type: "XObject",
        Subtype: "Image",
        Width: canvas.width,
        Height: canvas.height,
        ColorSpace: "DeviceRGB",
        BitsPerComponent: 8,
        Filter: "DCTDecode",
      },
    );
    pdf.context.assign(ref, replacement);
  }
  const result = await pdf.save();
  return result.length < data.length ? result : data;
}
