import {
  ListChecks,
  Minimize2,
  Undo2,
  Redo2,
  Trash2,
  Move,
  Combine,
  Scissors,
  Copy,
  Check,
  X,
} from "lucide";
import {
  desktop,
  exportGroup,
  compressPdf,
  native,
  pickFiles,
  remember,
  savePages,
  setDirty,
} from "./api.js";
import { pageStrip } from "./pages.js";
import { editHistory, pageList, splitPlan } from "./edit.js";
import { textSearch, copySelection } from "./text.js";
import {
  fileInfo,
  displayPath,
  notify,
  $,
  home,
  menu,
  viewer,
  dialog,
  load,
  button,
  message,
} from "./dom.js";

import { markup } from "./markup.js";
export function setupViewer(refresh, register) {
  const stage = $("#stage"),
    thumbs = $("#thumbs"),
    number = $("#number");
  const pages = $("#pages");
  let columns = 1,
    idle,
    swipe = 0,
    lastWheel = 0;
  let strip,
    current,
    index,
    count,
    stride,
    zoom,
    timer,
    history,
    sources,
    preview,
    busy = false;
  const undo = button(
    "Undo",
    Undo2,
    () => {
      history.undo();
      rebuild(index);
    },
    true,
  );
  const redo = button(
    "Redo",
    Redo2,
    () => {
      history.redo();
      rebuild(index);
    },
    true,
  );
  const remove = button(
    "Delete page",
    Trash2,
    () => {
      history.change(history.pages.filter((_, n) => n !== index));
      rebuild(index);
    },
    true,
  );
  const move = button(
    "Move page",
    Move,
    () =>
      form(
        "Move page",
        "Move page " + (index + 1) + " to position (1–" + count + ")",
        String(index + 1),
        "Move",
        (value) => {
          const to = Number(value) - 1;
          history.move(index, to);
          rebuild(to);
        },
      ),
    true,
  );
  const copy = button("Copy selection", Copy, copySelection, true);
  copy.onmousedown = (e) => e.preventDefault();
  const merge = button("Merge PDFs", Combine, () => append(), true);
  const split = button("Split or extract pages", Scissors, splitDialog, true);
  const paint = markup(form, (page, marks) => {
    const next = history.pages.slice();
    next[page] = { ...next[page], marks };
    history.change(next);
    // Keep the viewport steady while writing multiple strokes.
    strip.updateMarks(page, next);
    updateActions();
  });
  const fields = button("Fill form", ListChecks, fillForm, true);
  const compress = button("Compress PDF", Minimize2, compression, true);
  $("#tools").append(
    fields,
    copy,
    undo,
    redo,
    move,
    remove,
    merge,
    split,
    compress,
  );
  async function fillForm() {
    const plan = history.pages;
    if (
      plan.length !== sources[0].count ||
      plan.some((p, i) => p.doc !== sources[0] || p.index !== i)
    )
      return notify(
        "Fill form",
        "Fill forms before changing the page order or merging PDFs.",
      );
    viewer.inert = busy = true;
    try {
      if (native && !(await sources[0].hasForm()))
        return notify("Fill form", "No editable fields were found.");
      const { editFields } = await import("./pdf-edit.js");
      await editFields(
        await exportGroup(pageList(sources[0])),
        plan[0].values || new Map(),
        (values) => {
          history.change(plan.map((p) => ({ ...p, values })));
          rebuild(index);
        },
      );
    } catch (e) {
      notify("Could not read form", String(e), "error");
    } finally {
      viewer.inert = busy = false;
    }
  }
  function compression() {
    message(
      "Compress PDF",
      "Small reduces image detail most. Text and already optimized PDFs may shrink very little.",
    );
    const select = document.createElement("select"),
      report = document.createElement("output");
    select.setAttribute("aria-label", "Compression preset");
    for (const name of ["Small", "Balanced", "High quality"])
      select.add(new Option(name, name));
    select.value = "Balanced";
    let output, source;
    const apply = button("Save copy", Check, () => {
      dialog.close();
      save(
        "compress",
        [history.pages],
        current.name.replace(/\.pdf$/i, "") + "-compressed.pdf",
        output,
      );
    });
    apply.className = "primary";
    $("#detail").append(select, report, apply);
    select.onchange = async () => {
      apply.disabled = select.disabled = true;
      report.textContent = "Measuring...";
      try {
        source ??= await exportGroup(history.pages);
        if (!select.isConnected) return;
        output = await compressPdf(source, select.value);
        if (!select.isConnected || !history) return;
        const before = history.dirty
          ? source.length
          : current.size || source.length;
        const size = (n) => n.toLocaleString() + " bytes";
        report.textContent =
          "Before  " +
          size(before) +
          "\nAfter     " +
          size(output.length) +
          (output.length >= before
            ? "\nNo size reduction with this preset."
            : "\n" +
              (100 * (1 - output.length / before)).toFixed(1) +
              "% smaller");
        apply.disabled = output.length >= before;
      } catch (e) {
        report.textContent = String(e);
      } finally {
        select.disabled = false;
      }
    };
    select.onchange();
  }
  function form(title, hint, value, label, accept) {
    message(title, hint);
    const input = document.createElement("input");
    input.setAttribute("aria-label", title);
    input.value = value;
    const error = document.createElement("output");
    const submit = button(label, Check, () => {
      try {
        accept(input.value);
        dialog.close();
      } catch (e) {
        error.textContent = e.message;
      }
    });
    submit.className = "primary";
    input.onkeydown = (e) => {
      if (e.key === "Enter") submit.click();
    };
    $("#detail").append(input, error, submit);
    input.select();
  }
  function splitDialog() {
    const cut = Math.min(index + 1, count - 1);
    form(
      "Split or extract pages",
      "Use commas or ranges to select pages. Separate PDFs with a semicolon. One range extracts a copy.",
      count === 1 ? "1" : "1-" + cut + "; " + (cut + 1) + "-" + count,
      "Export",
      (value) => {
        const groups = splitPlan(value, history.pages);
        save("split", groups);
      },
    );
  }

  function select(n, force = false) {
    const changed = n !== index || force;
    index = n;
    if (changed) {
      number.value = index + 1;
      $("#prev").disabled = !index;
      $("#next").disabled = index === count - 1;
      const ref = history.pages[index];
      if (ref.doc === sources[0])
        remember(current, ref.index, 0).catch((e) =>
          notify("Could not save reading position", String(e), "error"),
        );
    }
    strip.paint(index, changed);
  }
  function jump(n) {
    const page = Math.min(count - 1, Math.max(0, n));
    number.value = page + 1;
    stage.scrollTop = Math.floor(page / columns) * stride;
    select(page);
  }
  function layout(pointer) {
    const old = pointer && pages.getBoundingClientRect(),
      oldStride = stride;
    const editorHeight = $("#editor").offsetHeight;
    viewer.style.setProperty("--editor-height", editorHeight + "px");
    stride = strip.layout(
      zoom,
      columns,
      viewer.clientHeight - editorHeight,
      index,
    );
    $("#spread").setAttribute("aria-pressed", columns === 2);
    $("#zoom").textContent = Math.round(zoom * 100) + "%";
    $("#minus").disabled = zoom <= 0.25;
    $("#plus").disabled = zoom >= 4;
    if (pointer) {
      strip.paint(index, false);
      const next = pages.getBoundingClientRect();
      stage.scrollBy(
        (pointer.clientX - old.left) * (next.width / old.width - 1) +
          next.left -
          old.left,
        (pointer.clientY - old.top) * (stride / oldStride - 1) +
          next.top -
          old.top,
      );
      strip.paint(index, false);
    } else {
      stage.scrollLeft = (stage.scrollWidth - stage.clientWidth) / 2;
      jump(index);
    }
  }
  function updateActions() {
    undo.disabled = !history.canUndo;
    redo.disabled = !history.canRedo;
    const filled = history.pages[0].values?.size || 0;
    fields.dataset.count = filled || "";
    fields.title = filled ? "Fill form (" + filled + " changed)" : "Fill form";
    move.disabled = remove.disabled = count === 1 || !!filled;
    merge.disabled = split.disabled = !current.pdf || !!filled;
    $("#title").classList.toggle("dirty", history.dirty && current.pdf);
    $("#save").disabled = !current.pdf || !history.dirty;
    setDirty(history.dirty && current.pdf);
  }
  function releasePreview() {
    preview?.doc.then(
      (doc) => doc.close(),
      () => {},
    );
    preview = null;
  }
  function rebuild(at) {
    strip?.close();
    count = history.pages.length;
    index = Math.min(at, count - 1);
    $("#total").textContent = "/ " + count;
    number.max = count;
    $("#spread").disabled = count === 1;
    if (count === 1) columns = 1;
    $("#rail").disabled = count === 1;
    if (count === 1) thumbs.hidden = true;
    $("#rail").setAttribute("aria-expanded", String(!thumbs.hidden));
    updateActions();
    const text = textSearch(history.pages, jump);
    const values = history.pages[0].values;
    if (preview?.values !== values) releasePreview();
    if (values?.size && !preview) {
      // One transient renderer for the active form state, even across undo and redo.
      const doc = exportGroup(
        pageList(sources[0]).map((p) => ({ ...p, values })),
      ).then((bytes) => load({ pdf: true, file: new Blob([bytes]) }));
      preview = { values, doc };
    }
    strip = pageStrip(
      history.pages,
      stage,
      thumbs,
      jump,
      text,
      paint,
      preview?.doc,
    );
    layout();
    select(index, true);
  }
  async function openItem(item, action, others = []) {
    menu.hidePopover();
    if (
      ["Merge", "Split", "Compress"].includes(action) &&
      [item, ...others].some((f) => !f.pdf)
    )
      return notify(action, "Choose PDF files only.");
    if (busy || current) return;
    busy = home.inert = true;
    try {
      const doc = await load(item);
      sources = [doc];
      current = item;
      current.opened = Date.now();
      history = editHistory(doc);
      home.hidden = true;
      viewer.hidden = false;
      $("#title").textContent = item.name;
      for (const b of [
        $("#find"),
        $("#saveAs"),
        merge,
        split,
        copy,
        fields,
        compress,
      ])
        b.disabled = !item.pdf;
      paint.reset(item.pdf);
      columns = zoom = 1;
      syncFade();
      swipe = 0;
      thumbs.hidden = true;
      $("#pages").classList.toggle("inverted", action === "Invert");
      const start = Math.min(item.position?.page ?? 0, doc.count - 1);
      if (action === "Rotate") history.rotate(start);
      rebuild(start);
      stage.focus({ preventScroll: true });
      busy = false;
      wake();
      if (action === "Merge") await append(others);
      if (action === "Split") splitDialog();
      if (action === "Compress") compression();
    } catch (e) {
      notify("Could not open file", String(e), "error");
    } finally {
      busy = home.inert = false;
    }
  }
  async function append(items = []) {
    if (busy) return;
    if (!items.length && !desktop) return $("#append").click();
    const added = [];
    busy = viewer.inert = true;
    try {
      if (!items.length) items = (await pickFiles(false))?.[1] || [];
      if (!items.length) return;
      if (items.some((f) => !f.pdf)) throw Error("Choose PDFs only.");
      for (const item of items) added.push(await load(item));
      const first = count;
      history.change(history.pages.concat(added.flatMap(pageList)));
      sources.push(...added);
      thumbs.hidden = false;
      rebuild(first);
    } catch (e) {
      for (const doc of added) doc.close();
      notify("Could not merge", String(e), "error");
    } finally {
      busy = viewer.inert = false;
    }
  }
  $("#append").onchange = (e) => {
    const items = Array.from(e.target.files, (file) => ({
      file,
      pdf: /\.pdf$/i.test(file.name),
    }));
    e.target.value = "";
    if (items.length) append(items);
  };
  function close() {
    strip.close();
    strip = null;
    releasePreview();
    sources.forEach((doc) => doc.close());
    sources = history = current = null;
    setDirty(false);
    viewer.hidden = true;
    home.hidden = false;
    wake();
    refresh();
  }
  async function save(mode, groups = [history.pages], outputName, compressed) {
    const closeAfter = mode === "close";
    if (closeAfter) mode = "save";
    if (busy || !current.pdf) return;
    if (native && !desktop && mode === "as" && !outputName) {
      return form(
        "Save As",
        "Save a separate PDF in the local rustyView library.",
        current.name.replace(/\.pdf$/i, "") + "-copy.pdf",
        "Save",
        (value) => {
          const stem = value
            .trim()
            .replace(/\.pdf$/i, "")
            .trim();
          if (!stem || /[\\/]/.test(stem))
            throw Error("Enter a file name without a path.");
          save(mode, groups, stem + ".pdf");
        },
      );
    }
    busy = viewer.inert = true;
    try {
      const result = await savePages(
        sources[0],
        groups,
        mode,
        current,
        outputName,
        compressed,
      );
      if (!result) return;
      const outputs = result.files.map(register);
      if (mode === "split" || mode === "compress") {
        for (const file of outputs) {
          file.opened = Date.now();
          await remember(file, 0, 0);
        }
      } else {
        const file = outputs[0];
        file.position = { page: index, offset: 0 };
        close();
        if (!closeAfter) {
          busy = false;
          await openItem(file);
        }
      }
      notify(
        "Saved",
        (native && !desktop ? "Saved in the local rustyView library\n" : "") +
          outputs.map((f) => f.name).join(", ") +
          (result.backup
            ? "\nBackup saved at " + displayPath(result.backup)
            : ""),
        "success",
      );
    } catch (e) {
      notify("Could not save PDF", String(e), "error");
    } finally {
      busy = viewer.inert = false;
    }
  }
  $("#save").onclick = () => save("save");
  $("#saveAs").onclick = () => save("as");
  $("#info").onclick = () => fileInfo(current, sources[0].count);
  $("#back").onclick = () => {
    if (busy || !current) return;
    if (!current.pdf || !history.dirty) return close();
    message(
      "Unsaved changes",
      "Save changes to " + current.name + " before returning to the library?",
    );
    $("#detail").append(
      button("Save", Check, () => {
        dialog.close();
        save("close");
      }),
      button("Discard edits", X, () => {
        dialog.close();
        close();
      }),
    );
  };
  window.addEventListener("beforeunload", (e) => {
    if (!desktop && current?.pdf && history.dirty) {
      e.preventDefault();
      e.returnValue = true;
    }
  });
  const autoFade = $("#autoFade");
  function syncFade() {
    const enabled = Number(localStorage.getItem("fadeSeconds") ?? 3) > 0;
    autoFade.setAttribute("aria-pressed", enabled);
    autoFade.title = enabled ? "Disable auto-fade" : "Enable auto-fade";
  }
  autoFade.onclick = () => {
    const delay = Number(localStorage.getItem("fadeSeconds") ?? 3);
    if (delay) localStorage.setItem("previousFade", delay);
    localStorage.setItem(
      "fadeSeconds",
      delay ? 0 : localStorage.getItem("previousFade") || 3,
    );
    syncFade();
    stage.focus({ preventScroll: true });
    wake();
  };
  function wake() {
    clearTimeout(idle);
    viewer.classList.remove("idle");
    if (!current) return;
    const seconds = Number(localStorage.getItem("fadeSeconds") ?? 3);
    if (seconds > 0)
      idle = setTimeout(() => {
        if (
          !dialog.open &&
          $("#searchbar").hidden &&
          !window.getSelection()?.toString() &&
          !viewer.querySelector("button:focus-visible, input:focus") &&
          pages.dataset.tool === "Select text"
        )
          viewer.classList.add("idle");
      }, seconds * 1000);
  }
  for (const event of [
    "pointermove",
    "pointerdown",
    "keydown",
    "focusin",
    "click",
  ])
    document.addEventListener(event, wake, { passive: true });
  window.addEventListener("wheel", wake, { capture: true, passive: true });
  dialog.addEventListener("close", wake);
  $("#spread").onclick = () => {
    columns = columns === 1 ? 2 : 1;
    layout();
  };
  pages.addEventListener(
    "pointerdown",
    (e) => {
      const slot = e.target.closest("[data-slot]");
      if (columns === 2 && slot) select(+slot.dataset.slot);
    },
    true,
  );
  stage.onscroll = () => {
    if (!strip) return;
    if (
      viewer.classList.contains("idle") &&
      stage.scrollTop + stage.clientHeight < stage.scrollHeight - 1
    )
      wake();
    const threshold = Math.min(stride / 2, stage.clientHeight * 0.45);
    const row = Math.max(0, Math.floor((stage.scrollTop + threshold) / stride));
    select(
      row === Math.floor(index / columns)
        ? index
        : Math.min(count - 1, row * columns),
    );
  };
  thumbs.onscroll = () => strip?.paint(index, false);
  $("#rail").onclick = () => {
    thumbs.hidden = !thumbs.hidden;
    $("#rail").setAttribute("aria-expanded", String(!thumbs.hidden));
    layout();
    strip.paint(index, true);
  };
  $("#prev").onclick = () => jump(index - 1);
  $("#next").onclick = () => jump(index + 1);
  number.onchange = () => jump(Math.trunc(+number.value) - 1);
  function magnify(step) {
    zoom = Math.min(4, Math.max(0.25, zoom + step));
    layout();
  }
  $("#plus").onclick = () => magnify(0.25);
  $("#minus").onclick = () => magnify(-0.25);
  $("#zoom").onclick = () => {
    zoom = 1;
    layout();
  };
  let controlDown = false;
  window.addEventListener("keydown", (e) => {
    if (e.key === "Control" || e.key === "Meta") controlDown = true;
  });
  window.addEventListener("keyup", (e) => {
    if (e.key === "Control" || e.key === "Meta") controlDown = false;
  });
  window.addEventListener("blur", () => (controlDown = false));
  viewer.addEventListener(
    "wheel",
    (e) => {
      if (!strip || busy) return;
      if (e.timeStamp - lastWheel > 200) swipe = 0;
      lastWheel = e.timeStamp;
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        swipe = 0;
        if (!stage.contains(e.target) || !e.deltaY) return;

        // Chromium reports a trackpad pinch as Ctrl+wheel without a Control keydown.
        const factor =
          controlDown || e.deltaMode
            ? Math.pow(1.25, -Math.sign(e.deltaY))
            : Math.exp(-e.deltaY / 100);
        const next = Math.min(4, Math.max(0.25, zoom * factor));
        if (next !== zoom) {
          zoom = next;
          layout(e);
        }
      } else if (
        stage.contains(e.target) &&
        e.deltaX < -2 * Math.abs(e.deltaY) &&
        !e.shiftKey &&
        zoom <= 1 &&
        stage.scrollWidth <= stage.clientWidth &&
        localStorage.getItem("swipeBack") !== "false"
      ) {
        swipe -= e.deltaX;
        if (swipe >= 100) $("#back").click();
      } else swipe = 0;
    },
    { passive: false },
  );
  $("#rotate").onclick = () => {
    history.rotate(index);
    rebuild(index);
  };
  $("#invert").onclick = () => $("#pages").classList.toggle("inverted");
  window.onkeydown = (e) => {
    if (busy || dialog.open || menu.matches(":popover-open")) return;
    if (e.key === "Escape") {
      if (!$("#searchbar").hidden) $("#stopFind").click();
      else if (strip && $("#pages").dataset.tool !== "Select text")
        paint.select("Select text");
      else if (strip) $("#back").click();
      else {
        home.classList.remove("expanded");
        refresh();
      }
      return;
    }
    if (!strip && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "o") {
      e.preventDefault();
      $("#open").click();
      return;
    }
    if (!strip) return;
    const key = e.key.toLowerCase();
    if (e.ctrlKey || e.metaKey) {
      if (e.target.tagName === "INPUT" && !["f", "s"].includes(key)) return;
      const action = {
        f: $("#find"),
        g: number,
        r: $("#rotate"),
        b: $("#rail"),
        s: e.shiftKey ? $("#saveAs") : $("#save"),
        z: e.shiftKey ? redo : undo,
        y: redo,
        "+": $("#plus"),
        "=": $("#plus"),
        "-": $("#minus"),
        0: $("#zoom"),
      }[key];
      if (action) {
        e.preventDefault();
        if (action === number) {
          number.focus();
          number.select();
        } else action.click();
      }
    } else if (
      current.pdf &&
      e.target.tagName !== "INPUT" &&
      !e.altKey &&
      ["h", "p", "t", "v", "e", "s"].includes(key)
    ) {
      paint.select(
        {
          h: "Highlight",
          p: "Pen",
          t: "Text",
          v: "Select text",
          e: "Eraser",
          s: "Signature",
        }[key],
      );
    } else if (
      e.target.tagName !== "INPUT" &&
      (key === "arrowleft" || key === "arrowright")
    ) {
      e.preventDefault();
      jump(index + (key === "arrowleft" ? -1 : 1));
    }
  };
  window.onresize = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (strip) layout();
    }, 100);
  };
  return openItem;
}
