// Keep DOM nodes only for visible pages and neighbors. Detached canvases form a per-document LRU.
export function pageStrip(plan, stage, thumbs, jump, text, markup, preview) {
  const pages = stage.firstElementChild;
  const cache = new Map();
  let bytes = 0,
    busy = false,
    closed = false,
    jobs = [];
  let stride, width, height, columns, activeRow;
  const ratios = new Map();
  function fitRow(row) {
    const first = row * columns;
    const last = Math.min(first + columns, plan.length);
    const size = (i) =>
      Math.min(width, height * (ratios.get(i) ?? width / height));
    const span = size(first) + (last === first + 2 ? 12 + size(first + 1) : 0);
    if (row === activeRow) {
      pages.style.width = Math.ceil(span) + "px";
      // Let wider neighboring pages use the visible margins without adding pan distance.
      pages.style.overflowClipMargin =
        Math.max(8, (stage.clientWidth - span) / 2) + "px";
    }
    let offset = -span / 2;
    for (let i = first; i < last; i++) {
      const slot = pages.querySelector('[data-slot="' + i + '"]');
      if (slot) {
        slot.style.width = size(i) + "px";
        slot.style.left = "calc(50% + " + offset + "px)";
      }
      offset += size(i) + 12;
    }
  }
  const row = 144;
  const previous = new Map();
  function put(key, canvas) {
    cache.set(key, canvas);
    bytes += canvas.width * canvas.height * 4;
    trim();
  }
  function trim() {
    for (const [id, old] of cache) {
      if (bytes <= 64 * 1024 * 1024) break;
      if (old.isConnected) continue;
      bytes -= old.width * old.height * 4;
      cache.delete(id);
      old.width = 0;
    }
  }
  function mount(slot, canvas, index) {
    const angle = 90 * plan[index].turns;
    if (slot.parentElement === rail) {
      canvas.style.transform = "rotate(" + angle + "deg)";
      slot.prepend(canvas);
      return;
    }
    const scale = Math.min(
      (angle % 180 ? height : width) / canvas.width,
      (angle % 180 ? width : height) / canvas.height,
    );
    ratios.set(
      index,
      angle % 180 ? canvas.height / canvas.width : canvas.width / canvas.height,
    );
    fitRow(Math.floor(index / columns));
    const sheet = document.createElement("div");
    sheet.className = "sheet";
    sheet.style.width = canvas.width * scale + "px";
    sheet.style.height = canvas.height * scale + "px";
    sheet.style.transform = "rotate(" + angle + "deg)";
    sheet.append(canvas);
    slot.replaceChildren(sheet);
    text.attach(sheet, index);
    markup.mount(sheet, index, plan[index]);
  }
  async function render() {
    if (busy || closed) return;
    busy = true;
    while (jobs.length && !closed) {
      const { slot, key, index, w, h } = jobs.shift();
      if (!slot.isConnected || cache.has(key)) continue;
      const canvas = document.createElement("canvas");
      canvas.dataset.index = index;
      canvas.setAttribute("aria-label", "Page " + (index + 1));
      try {
        const page = plan[index];
        const doc = preview ? await preview : page.doc;
        if (closed) continue;
        await doc.draw(canvas, page.index, w, h);
        if (!slot.isConnected || closed) continue;
        mount(slot, canvas, index);
        put(key, canvas);
      } catch (error) {
        if (slot.isConnected)
          slot.textContent = "Page " + (index + 1) + " unavailable";
        console.error(error);
      }
    }
    busy = false;
  }
  function fill(parent, top, visible, step, current) {
    const small = parent !== pages;
    const cols = small ? 1 : columns;
    const start = Math.max(0, Math.floor(top / step) - 1) * cols;
    const end = Math.min(
      plan.length,
      (Math.ceil((top + visible) / step) + 1) * cols,
    );
    for (const child of [...parent.children]) {
      const n = +child.dataset.slot;
      if (n < start || n >= end) child.remove();
    }
    const ratio = small ? 1.5 : Math.min(2, devicePixelRatio);
    const order = Array.from({ length: end - start }, (_, i) => start + i);
    order.sort((a, b) => Math.abs(a - current) - Math.abs(b - current));
    for (const index of order) {
      const turn = plan[index].turns % 2;
      const w = Math.ceil((small ? 96 : turn ? height : width) * ratio);
      const h = Math.ceil((small ? 105 : turn ? width : height) * ratio);
      const key = [small, index, w, h].join("/");
      let slot = parent.querySelector('[data-slot="' + index + '"]');
      if (!slot) {
        slot = document.createElement(small ? "button" : "div");
        slot.dataset.slot = index;
        slot.style.top = Math.floor(index / cols) * step + "px";
        if (small) {
          slot.append(String(index + 1));
          slot.title = "Go to page " + (index + 1);
          slot.onclick = () => jump(index);
        }
        const after = [...parent.children].find(
          (child) => +child.dataset.slot > index,
        );
        parent.insertBefore(slot, after || null);
      }
      if (small)
        slot.setAttribute("aria-current", index === current ? "page" : "false");
      const canvas = cache.get(key);
      if (canvas) {
        cache.delete(key);
        cache.set(key, canvas);
        if (!slot.contains(canvas)) mount(slot, canvas, index);
      } else {
        const fallback = !small && previous.get(index);
        if (fallback && !slot.firstElementChild) mount(slot, fallback, index);
        jobs.push({ slot, key, index, w, h });
      }
    }
  }
  const rail = document.createElement("div");
  rail.style.height = plan.length * row + "px";
  thumbs.replaceChildren(rail);
  function paint(current, follow) {
    jobs = [];
    if (Math.floor(current / columns) !== activeRow) {
      activeRow = Math.floor(current / columns);
      fitRow(activeRow);
    }
    fill(pages, stage.scrollTop, stage.clientHeight, stride, current);
    previous.clear();
    if (!thumbs.hidden) {
      if (
        follow &&
        (current * row < thumbs.scrollTop ||
          (current + 1) * row > thumbs.scrollTop + thumbs.clientHeight)
      )
        thumbs.scrollTop = current * row - (thumbs.clientHeight - row) / 2;
      fill(rail, thumbs.scrollTop, thumbs.clientHeight, row, current);
    }
    trim();
    render();
  }
  function layout(zoom, cols, available, current) {
    activeRow = Math.floor(current / cols);
    columns = cols;
    const gap = cols === 2 ? 12 : 0;
    width = Math.max(
      1,
      Math.floor(((stage.clientWidth - 40) * zoom - gap) / cols),
    );
    height = Math.max(1, Math.floor((available - 108) * zoom));
    stride = height + 24;
    // Keep the last bitmap visible while zooming requests a new size.
    for (const canvas of pages.querySelectorAll("canvas"))
      previous.set(+canvas.dataset.index, canvas);
    pages.replaceChildren();
    fitRow(activeRow);
    pages.style.height =
      (Math.ceil(plan.length / cols) - 1) * stride +
      Math.max(height + 68, available - 40) +
      "px";
    pages.style.setProperty("--height", height + "px");

    return stride;
  }
  function updateMarks(index, next) {
    // Point subsequent mounts at the new snapshot without mutating undo history.
    plan = next;
    const sheet = pages.querySelector("[data-slot='" + index + "'] .sheet");
    if (!sheet) return;
    sheet.querySelector(".markup")?.remove();
    markup.mount(sheet, index, plan[index]);
  }
  function close() {
    closed = true;
    pages.replaceChildren();
    thumbs.replaceChildren();
    cache.clear();
    text.close();
  }
  return { paint, layout, close, updateMarks };
}
