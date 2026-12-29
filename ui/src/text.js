import { $, message } from "./dom.js";

const measure = document.createElement("canvas").getContext("2d");
measure.font = "100px sans-serif";

export function textSearch(pages, jump) {
  const input = $("#findText"),
    bar = $("#searchbar"),
    status = $("#matches");
  const cache = new Map();
  let results = [],
    selected = -1,
    version = 0,
    timer;
  function load(page) {
    if (!cache.has(page)) {
      const { doc, index } = pages[page];
      cache.set(page, doc.text(index));
      if (cache.size > 12) cache.delete(cache.keys().next().value);
    }
    return cache.get(page);
  }
  function paint(layer) {
    const page = +layer.dataset.page;
    const hits = results.filter((hit) => hit.page === page);
    const width = layer.clientWidth,
      height = layer.clientHeight;
    const fragment = document.createDocumentFragment();
    let offset = 0;
    for (const run of layer.runs) {
      const span = document.createElement("span");
      const { x, y, w, h, angle, text } = run;
      const a = w * width,
        b = h * height;
      const vertical = Math.abs(Math.sin((angle * Math.PI) / 180)) > 0.7;
      const length = vertical ? b : a;
      const size = vertical ? a : b;
      const measured = Math.max(1, measure.measureText(text.trimEnd()).width);
      const scale = length / measured;
      span.style.width = measured + "px";
      const style = span.style;
      style.left = (x + w / 2) * 100 + "%";
      style.top = (y + h / 2) * 100 + "%";
      style.transform =
        "translate(-50%,-50%) rotate(" +
        angle +
        "deg) scale(" +
        scale +
        "," +
        size / 100 +
        ")";
      const end = offset + text.length;
      let start = offset;
      for (const hit of hits) {
        if (hit.start >= end) break;
        if (hit.end <= offset) continue;
        const mark = document.createElement("mark");
        if (hit === results[selected]) mark.className = "current";
        const cut = Math.max(offset, hit.start);
        span.append(text.slice(start - offset, cut - offset));
        mark.textContent = text.slice(cut - offset, hit.end - offset);
        span.append(mark);
        start = Math.min(hit.end, end);
      }
      span.append(text.slice(start - offset));
      fragment.append(span);
      offset = end;
    }
    layer.replaceChildren(fragment);
  }
  function reveal() {
    const mark = $("#pages mark.current");
    if (!mark) return;
    const box = mark.getBoundingClientRect(),
      stage = $("#stage"),
      view = stage.getBoundingClientRect();
    if (
      box.top < view.top ||
      box.bottom > view.bottom - 70 ||
      box.left < view.left ||
      box.right > view.right
    )
      mark.scrollIntoView({ block: "center", inline: "center" });
  }
  async function attach(sheet, page) {
    if (!pages[page].doc.text) return;
    const layer = document.createElement("div");
    layer.className = "textLayer";
    layer.dataset.page = page;
    sheet.append(layer);
    try {
      layer.runs = await load(page);
      if (layer.isConnected) {
        paint(layer);
        if (results[selected]?.page === page) reveal();
      }
    } catch (error) {
      layer.title = String(error);
    }
  }
  function refresh() {
    for (const layer of document.querySelectorAll(".textLayer"))
      if (layer.runs) paint(layer);
    status.value = results.length
      ? selected + 1 + " / " + results.length
      : input.value.trim()
        ? "No matches"
        : "";
    $("#earlier").disabled = $("#later").disabled = !results.length;
  }
  function step(delta) {
    if (!results.length) return;
    selected = (selected + delta + results.length) % results.length;
    jump(results[selected].page);
    refresh();
    reveal();
  }
  async function search() {
    const request = ++version;
    const query = input.value.trim();
    results = [];
    selected = -1;
    refresh();
    if (!query) return;
    const escaped = query
      .replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
      .replace(/\s+/g, "\\s+");
    const pattern = new RegExp(escaped, "giu");
    try {
      for (let page = 0; page < pages.length; page++) {
        const runs = await load(page);
        if (request !== version) return;
        const str = runs.map((r) => r.text).join("");
        for (const hit of str.matchAll(pattern)) {
          results.push({
            page,
            start: hit.index,
            end: hit.index + hit[0].length,
          });
        }
        if (selected < 0 && results.length) step(1);
        status.value =
          (results.length
            ? selected + 1 + " / " + results.length + " · "
            : "") + "Searching…";
      }
      refresh();
    } catch (error) {
      if (request === version) status.value = String(error);
    }
  }
  function close() {
    clearTimeout(timer);
    version++;
    results = [];
    selected = -1;
    input.value = "";
    bar.hidden = true;
    refresh();
  }
  input.oninput = () => {
    results = [];
    selected = -1;
    version++;
    clearTimeout(timer);
    timer = setTimeout(search, 150);
  };
  input.onkeydown = (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
    if (e.key === "Enter") {
      e.preventDefault();
      clearTimeout(timer);
      if (results.length) step(e.shiftKey ? -1 : 1);
      else search();
    }
  };
  $("#earlier").onclick = () => step(-1);
  $("#later").onclick = () => step(1);
  $("#stopFind").onclick = close;
  $("#find").onclick = () => {
    bar.hidden = false;
    input.focus();
    input.select();
  };
  return { attach, close };
}

export async function copySelection() {
  const range = window.getSelection();
  if (!range?.toString() || !$("#pages").contains(range.anchorNode)) {
    message("Copy text", "Drag over document text first.");
    return;
  }
  try {
    await navigator.clipboard.writeText(range.toString());
  } catch {
    if (!document.execCommand("copy"))
      message("Copy text", "Use Ctrl+C to copy the selected text.");
  }
}
