import { isTauri, invoke } from "@tauri-apps/api/core";
export const native = isTauri();
export const desktop =
  native && !/Android|iPhone|iPad/i.test(navigator.userAgent);

export const pickFiles = (folder) => invoke("pick_files", { folder });
export const readImage = async (id) =>
  new Blob([await invoke("read_image", { id })]);

export async function nativeDocument(item) {
  const input = item.url
    ? await (await fetch(item.url)).arrayBuffer()
    : item.file
      ? await item.file.arrayBuffer()
      : { id: item.id };
  const { id, page_count } = await invoke("open_document", input);
  return {
    id,
    count: page_count,
    hasForm: () => invoke("has_form", { id }),
    text: (index) => invoke("page_text", { id, index }),
    close: () => invoke("close_document", { id }),
    async draw(canvas, index, w, h) {
      const raw = await invoke("render_page", {
        id,
        index,
        width: Math.ceil(w),
        height: Math.ceil(h),
      });
      const bytes =
        raw instanceof ArrayBuffer ? raw : new Uint8Array(raw).buffer;
      const size = new DataView(bytes, bytes.byteLength - 8);
      canvas.width = size.getUint32(0, true);
      canvas.height = size.getUint32(4, true);
      const pixels = new Uint8ClampedArray(bytes, 0, bytes.byteLength - 8);
      canvas
        .getContext("2d")
        .putImageData(new ImageData(pixels, canvas.width, canvas.height), 0, 0);
    },
  };
}

// Pickers without persistent paths expose only a File. Keep opened files in IndexedDB.
let database;
function localStore() {
  return (database ??= new Promise((resolve, reject) => {
    const request = indexedDB.open("rustyView", 1);
    request.onupgradeneeded = () =>
      request.result
        .createObjectStore("recent", { keyPath: "id" })
        .createIndex("opened", "opened");
    request.onerror = () => reject(request.error);
    request.onsuccess = () => resolve(request.result);
  }));
}

export async function restore() {
  if (desktop) return invoke("recent_files");
  const db = await localStore();
  return new Promise((resolve, reject) => {
    const read = db.transaction("recent").objectStore("recent").getAll();
    read.onsuccess = () =>
      resolve([read.result, read.result.filter((r) => r.file)]);
    read.onerror = () => reject(read.error);
  });
}
let writes = Promise.resolve();
export function remember(item, page, offset) {
  item.position = { page, offset };
  const entry = { id: item.id, opened: item.opened, position: item.position };
  const write = async () => {
    if (desktop) return invoke("position", { item: entry });
    const db = await localStore();
    const { file, name, size, modified, pdf } = item;
    return new Promise((resolve, reject) => {
      const tx = db.transaction("recent", "readwrite");
      const store = tx.objectStore("recent");
      store.put({ ...entry, file, name, size, modified, pdf });
      const keys = store.index("opened").getAllKeys();
      keys.onsuccess = () =>
        keys.result
          .filter((key) => !String(key).startsWith("saved:"))
          .slice(0, -100)
          .forEach((key) => store.delete(key));
      tx.oncomplete = resolve;
      tx.onabort = () => reject(tx.error);
    });
  };
  writes = writes.catch(() => {}).then(write);
  return writes;
}

export const setDirty = (value) =>
  desktop ? invoke("set_dirty", { value }) : undefined;
const modified = (group) =>
  group.some((p) => p.marks?.length || p.values?.size);
export async function exportGroup(group) {
  const [{ doc }] = group;
  const fields = group.some((p) => p.values?.size);
  if (
    fields &&
    (group.length !== doc.count ||
      group.some((p, i) => p.doc !== doc || p.index !== i))
  )
    throw Error(
      "Save the filled form before rearranging, merging or splitting pages.",
    );
  const bytes = native
    ? new Uint8Array(
        await invoke("export_pdf", {
          id: doc.id,
          pages: group.map(({ doc, index, turns }) => ({
            source: doc.id,
            index,
            turns,
          })),
        }),
      )
    : await browserExport(group);
  return modified(group)
    ? (await import("./pdf-edit.js")).applyEdits(bytes, group)
    : bytes;
}

export async function compressPdf(bytes, preset) {
  if (desktop)
    return new Uint8Array(
      await invoke("compress_pdf", bytes, { headers: { "x-preset": preset } }),
    );
  return (await import("./pdf-edit.js")).compressPreview(bytes, preset);
}

export async function savePages(
  root,
  groups,
  mode,
  current,
  outputName,
  compressed,
) {
  const parts = groups.map((group) =>
    group.map(({ doc, index, turns }) => ({ source: doc.id, index, turns })),
  );
  const id = root.id;
  if (desktop) {
    const prepared = !!compressed || groups.some(modified);
    if (prepared) {
      for (const [i, group] of groups.entries()) {
        const data = compressed || (await exportGroup(group));
        await invoke("stage_output", data, {
          headers: { "x-document": id, "x-part": String(i) },
        });
      }
    }
    return invoke("save_document", { id, parts, mode, prepared });
  }
  const replace =
    native && mode === "save" && String(current.id).startsWith("saved:");
  const files = [];
  for (const [i, group] of groups.entries()) {
    const data = compressed || (await exportGroup(group));
    const filename =
      outputName ||
      (replace
        ? current.name
        : current.name.replace(/\.pdf$/i, "") +
          (groups.length > 1 ? "-part-" + (i + 1) : "-copy") +
          ".pdf");
    const file = new File([data], filename, { type: "application/pdf" });
    const item = {
      file,
      id: replace ? current.id : (native ? "saved:" : "") + crypto.randomUUID(),
      name: filename,
      size: file.size,
      pdf: true,
      modified: file.lastModified,
      opened: Date.now(),
    };
    if (!native) download(file);
    await remember(item, 0, 0);
    files.push(item);
  }
  return { files };
}

async function browserExport(group) {
  const { PDFDocument, degrees } = await import("pdf-lib");
  const first = group[0].doc;
  if (
    group.length === first.count &&
    group.every((p, i) => p.doc === first && p.index === i)
  ) {
    const pdf = await PDFDocument.load(await first.bytes());
    for (const { index, turns } of group) {
      if (!turns) continue;
      const page = pdf.getPage(index);
      page.setRotation(degrees((page.getRotation().angle + 90 * turns) % 360));
    }
    return pdf.save();
  }
  const pdf = await PDFDocument.create();
  const sources = new Map();
  for (const { doc, index, turns } of group) {
    if (!sources.has(doc))
      sources.set(doc, await PDFDocument.load(await doc.bytes()));
    const [copy] = await pdf.copyPages(sources.get(doc), [index]);
    copy.setRotation(degrees((copy.getRotation().angle + 90 * turns) % 360));
    pdf.addPage(copy);
  }
  return pdf.save();
}

function download(file) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = file.name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 30000);
}

export async function saveConversion(blob, name, format) {
  if (desktop)
    return invoke("save_conversion", await blob.arrayBuffer(), {
      headers: { "x-format": format },
    });
  download(new File([blob], name + "." + format, { type: blob.type }));
  return true;
}
