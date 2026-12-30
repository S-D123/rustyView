import { convert } from "./convert.js";
import { desktop, pickFiles, restore } from "./api.js";
import {
  Settings,
  Info,
  FolderOpen,
  RotateCw,
  Contrast,
  X,
  Folder,
  Ellipsis,
  FileText,
  Image,
  Combine,
  Minimize2,
  FileOutput,
  Share2,
  Scissors,
  Trash2,
} from "lucide";
import { samples, visible } from "./library.js";
import {
  $,
  home,
  menu,
  fileInfo,
  dialog,
  load,
  button,
  icon,
  notify,
  message,
  pending,
} from "./dom.js";
import { setupViewer } from "./viewer.js";
const files = $("#files"),
  actions = $("#actions");
const openItem = setupViewer(refresh, register);
const library = [...samples],
  selected = new Set();
let folder = "",
  filter = 0;
const folders = new Set(samples.map((s) => s.folder));
function navigate(name) {
  folder = name;
  $("#query").value = "";
  home.classList.remove("expanded");
  $("h1").textContent = name || "Recent";
  $("#recent").classList.toggle("active", !name);
  $("nav").replaceChildren(
    ...Array.from(folders, (f) => {
      const b = button(f, Folder, () => navigate(f));
      b.classList.toggle("active", f === name);
      return b;
    }),
  );
  refresh();
}
$("#drawer").onclick = () => home.classList.toggle("expanded");
$("main").addEventListener("click", (e) => {
  if (!e.target.closest("#drawer")) home.classList.remove("expanded");
});
$("#recent").onclick = () => navigate("");

function register(item) {
  const prior = library.find((f) => f.id === item.id);
  if (prior) return Object.assign(prior, item);
  library.push(item);
  return item;
}
function addFiles(base, items) {
  if (!items.length)
    return notify(
      "No supported files",
      "Choose PDFs, JPEG, PNG or WebP images.",
    );
  let group = base;
  if (base) {
    for (let n = 2; folders.has(group); n++) group = base + " (" + n + ")";
    folders.add(group);
  }
  const byId = new Map(library.map((item) => [item.id, item]));
  for (const item of items) {
    let prior = byId.get(item.id);
    if (!prior) {
      prior = { id: item.id, opened: 0 };
      library.push(prior);
      byId.set(item.id, prior);
    }
    Object.assign(prior, item);
    if (group) prior.folder = group;
  }
  $("#filters button").click();
  navigate(group);
  if (!group && items.length === 1) openItem(byId.get(items[0].id));
}
async function pick(folder) {
  if (!desktop) return $(folder ? "#folder" : "#picker").click();
  try {
    const result = await pickFiles(folder);
    if (result) addFiles(...result);
  } catch (error) {
    notify("Could not select files", String(error), "error");
  }
}
$("#add").onclick = () => pick(true);
$("#open").onclick = () => pick(false);
for (const selector of ["#picker", "#folder"])
  $(selector).onchange = (e) => {
    const files = [...e.target.files].filter((f) =>
      /\.(pdf|png|jpe?g|webp)$/i.test(f.name),
    );
    e.target.value = "";
    const base = files[0]?.webkitRelativePath.split("/")[0] || "";
    addFiles(
      base,
      files.map((file) => ({
        file,
        name: file.name,
        size: file.size,
        modified: file.lastModified,
        id: JSON.stringify([
          file.webkitRelativePath || file.name,
          file.size,
          file.lastModified,
        ]),
        pdf: /\.pdf$/i.test(file.name),
      })),
    );
  };
const theme = document.createElement("select");
theme.setAttribute("aria-label", "Appearance");
for (const option of ["System", "Light", "Dark"])
  theme.add(new Option(option, option));
theme.value = localStorage.getItem("appearance") || "System";
const system = matchMedia("(prefers-color-scheme: dark)");
function applyTheme() {
  document.documentElement.classList.toggle(
    "dark",
    theme.value === "Dark" || (theme.value === "System" && system.matches),
  );
}
system.onchange = applyTheme;
theme.onchange = () => {
  localStorage.setItem("appearance", theme.value);
  applyTheme();
};
applyTheme();
function setting(title, control, hint) {
  const label = document.createElement("label"),
    text = document.createElement("span");
  text.textContent = title;
  if (hint) {
    const note = document.createElement("small");
    note.textContent = hint;
    text.append(note);
  }
  label.append(text, control);
  return label;
}
function toggle(key, title, hint) {
  const input = document.createElement("input");
  input.type = "checkbox";
  input.setAttribute("role", "switch");
  input.checked =
    key === "liquidGlass"
      ? localStorage.getItem(key) === "true"
      : localStorage.getItem(key) !== "false";
  input.onchange = () => {
    localStorage.setItem(key, input.checked);
    if (key === "liquidGlass") applyGlass();
  };
  return setting(title, input, hint);
}
$("#settings").onclick = () => {
  message("Settings", "", Settings);
  const delay = document.createElement("input");
  delay.type = "number";
  delay.min = 0;
  delay.max = 3600;
  delay.value = localStorage.getItem("fadeSeconds") ?? 3;
  delay.onchange = () => {
    if (!delay.value || !delay.checkValidity())
      delay.value = localStorage.getItem("fadeSeconds") ?? 3;
    localStorage.setItem("fadeSeconds", delay.value);
  };
  $("#detail").append(
    setting("Appearance", theme),
    toggle(
      "liquidGlass",
      "Liquid Glass",
      "Use refractive controls and notifications.",
    ),
    toggle(
      "singleClick",
      "Open files with one click",
      "Turn off to use a double-click.",
    ),
    toggle(
      "swipeBack",
      "Swipe right to go back",
      "Use two fingers on the trackpad.",
    ),
    setting(
      "Hide controls after (seconds)",
      delay,
      "Set to 0 to keep controls visible.",
    ),
    button("Hide sample files", Trash2, () => {
      for (const s of samples) {
        const i = library.indexOf(s);
        if (i !== -1) library.splice(i, 1);
        folders.delete(s.folder);
      }
      dialog.close();
      navigate("");
    }),
  );
  glass?.settings();
};
let glass;
async function applyGlass() {
  if (localStorage.getItem("liquidGlass") === "true") {
    try {
      glass ??= await import("./glass.jsx");
      if (localStorage.getItem("liquidGlass") === "true") glass.enable();
    } catch (error) {
      localStorage.removeItem("liquidGlass");
      glass?.disable();
      dialog.close();
      notify("Could not enable Liquid Glass", String(error), "error");
    }
  } else glass?.disable();
}
function group(id, change) {
  const buttons = [...document.querySelectorAll(id + " button")];
  buttons.forEach(
    (b, i) =>
      (b.onclick = () => {
        buttons.forEach((x) => x.setAttribute("aria-pressed", x === b));
        change(i);
      }),
  );
}
group("#filters", (i) => {
  filter = i;
  refresh();
});
group("#views", (i) => files.classList.toggle("list", !!i));
applyGlass();
$("#query").oninput = $("#sort").onchange = refresh;

const queue = [];
let running = 0;
async function pump() {
  while (queue.length && running < 3) {
    const [item, canvas] = queue.shift();
    if (!canvas.isConnected || home.hidden) continue;
    running++;
    let doc;
    try {
      doc = await load(item);
      await doc.draw(canvas, 0, 600, 360);
      canvas.closest(".preview").classList.add("ready");
    } catch {
      canvas.replaceWith("Preview unavailable");
    } finally {
      running--;
      doc?.close();
      pump();
    }
  }
}
const observe = new IntersectionObserver(
  (entries) => {
    for (const { target, isIntersecting } of entries)
      if (isIntersecting) {
        observe.unobserve(target);
        queue.push([target.item, target]);
      }
    pump();
  },
  { rootMargin: "160px" },
);
function refresh() {
  selected.clear();
  bar();
  observe.disconnect();
  queue.length = 0;
  const results = visible(
    library,
    folder,
    filter,
    $("#query").value,
    $("#sort").selectedIndex,
  );
  files.replaceChildren(...results.map(card));
  if (!results.length) files.textContent = "No matching files";
}
function card(item) {
  const el = document.createElement("article");
  el.innerHTML =
    '<div class="preview"><canvas></canvas></div><input type="checkbox"><div class="caption"><div><strong></strong><small></small></div></div>';
  const canvas = el.querySelector("canvas"),
    box = el.querySelector("input"),
    caption = el.querySelector(".caption");
  if (!item.url) {
    canvas.item = item;
    observe.observe(canvas);
  } else {
    const img = document.createElement("img");
    img.alt = "";
    img.loading = "lazy";
    img.src = item.url + (item.pdf ? ".webp" : "");
    canvas.replaceWith(img);
  }
  box.setAttribute("aria-label", "Select " + item.name);
  box.onchange = () => {
    if (box.checked) selected.add(item);
    else selected.delete(item);
    bar();
  };
  caption.prepend(icon(item.pdf ? FileText : Image));
  el.className = item.pdf ? "pdf" : "image";
  el.querySelector("strong").textContent = item.name;
  el.querySelector("small").textContent = item.pdf
    ? "PDF  ·  " + (!item.url ? size(item.size) : "4 pages")
    : item.name.split(".").pop().toUpperCase() + "  ·  " + size(item.size);
  function context(e) {
    e.preventDefault();
    menu.replaceChildren(
      ...choices(selected.has(item) ? [...selected] : [item]),
    );
    menu.showPopover();
    menu.style.left =
      Math.max(4, Math.min(e.clientX, innerWidth - menu.offsetWidth - 6)) +
      "px";
    menu.style.top =
      Math.max(4, Math.min(e.clientY, innerHeight - menu.offsetHeight - 6)) +
      "px";
  }
  caption.append(button("More actions", Ellipsis, context, true));
  el.oncontextmenu = context;
  el.tabIndex = 0;
  el.title = item.name;
  el.onkeydown = (e) => {
    if (e.target === el && e.key === "Enter") openItem(item);
  };
  el.onclick = (e) => {
    if (
      !e.target.closest("input,button") &&
      (localStorage.getItem("singleClick") !== "false" || e.detail === 2)
    )
      openItem(item);
  };
  return el;
}
function size(n) {
  return n < 1048576
    ? Math.ceil(n / 1024) + " KB"
    : (n / 1048576).toFixed(1) + " MB";
}
function choices(items) {
  const first = items[0];
  return [
    button("Open", FolderOpen, () => openItem(first)),
    ...(items.length === 1
      ? [button("File info", Info, () => fileInfo(first))]
      : []),
    button("Convert", FileOutput, () =>
      items.length === 1
        ? convert(first)
        : notify("Convert", "Select one file first."),
    ),
    ...[
      ["Compress", Minimize2],
      ["Merge", Combine],
      ["Split", Scissors],
      ["Rotate", RotateCw],
      ["Invert", Contrast],
      ["Share", Share2],
    ].map(([label, i]) =>
      button(label, i, () =>
        label === "Merge"
          ? openItem(first, label, items.slice(1))
          : items.length === 1 &&
              ["Rotate", "Invert", "Split", "Compress"].includes(label)
            ? openItem(first, label)
            : ["Merge", "Split", "Rotate", "Invert", "Compress"].includes(label)
              ? notify(label, "Select one document first.")
              : pending(label),
      ),
    ),
  ];
}
function bar() {
  actions.hidden = !selected.size;
  actions.replaceChildren(
    selected.size + " selected",
    ...choices([...selected]),
    button("Clear selection", X, refresh, true),
  );
}

async function start() {
  try {
    const [history, entries] = await restore();
    library.push(...entries);
    const saved = new Map(history.map((item) => [item.id, item]));
    for (const item of library) {
      const match = saved.get(item.id);
      if (match)
        Object.assign(item, { position: match.position, opened: match.opened });
    }
  } catch (error) {
    notify("History unavailable", String(error), "error");
  }
  navigate("");
}
start();
