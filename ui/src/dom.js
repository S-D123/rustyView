import {
  createElement,
  Info,
  BookOpen,
  Timer,
  Clock3,
  Plus,
  Settings,
  Menu,
  Search,
  FolderOpen,
  ArrowDownWideNarrow,
  ChevronDown,
  LayoutGrid,
  List,
  ArrowLeft,
  RotateCw,
  Contrast,
  Save,
  ChevronLeft,
  ChevronRight,
  Minus,
  X,
} from "lucide";
const $ = (s) => document.querySelector(s);
const icons = {
  Info,
  BookOpen,
  Timer,
  Clock3,
  Plus,
  Settings,
  Menu,
  Search,
  FolderOpen,
  ArrowDownWideNarrow,
  ChevronDown,
  LayoutGrid,
  List,
  ArrowLeft,
  RotateCw,
  Contrast,
  Save,
  ChevronLeft,
  ChevronRight,
  Minus,
  X,
};
const icon = (i) => createElement(i, { "aria-hidden": "true" });
document
  .querySelectorAll("i")
  .forEach((i) => i.replaceWith(icon(icons[i.dataset.icon])));
function button(label, glyph, click, compact = false) {
  const b = document.createElement("button");
  b.title = label;
  if (compact) b.setAttribute("aria-label", label);
  b.append(icon(glyph));
  if (!compact) b.append(label);
  b.onclick = click;
  return b;
}
const home = $("#home"),
  viewer = $("#viewer"),
  menu = $("#menu"),
  dialog = $("dialog");
function message(title, detail, glyph) {
  menu.hidePopover();
  $("h2").textContent = title;
  dialog.classList.toggle("panel", !!glyph);
  if (glyph) $("h2").prepend(icon(glyph));
  $("#detail").textContent = detail;
  dialog.showModal();
}
dialog.onclose = () => {
  if (!dialog.open) $("#detail").replaceChildren();
};
$("#close").onclick = () => dialog.close();
export function notify(title, detail, type = "info") {
  menu.hidePopover();
  if (document.documentElement.classList.contains("glass")) {
    import("./glass.jsx").then(({ toast }) =>
      toast[type](title, { description: detail }),
    );
    return;
  }
  const card = document.createElement("div"),
    heading = document.createElement("strong");
  heading.textContent = title;
  card.className = type;
  const dismiss = () => card.remove();
  card.append(
    button("Dismiss notification", X, dismiss, true),
    heading,
    detail,
  );
  const notices = $("#notices");
  notices.append(card);
  while (notices.childElementCount > 3) notices.firstChild.remove();
  let timer;
  const resume = () => {
    clearTimeout(timer);
    timer = setTimeout(dismiss, type === "error" ? 12000 : 6500);
  };
  card.onmouseenter = () => clearTimeout(timer);
  card.onmouseleave = resume;
  card.addEventListener("focusin", card.onmouseenter);
  card.addEventListener("focusout", resume);
  resume();
}
const pending = (name) =>
  notify(name, "Planned for a later module. Your files are unchanged.");
const load = async (item) => (await import("./render.js")).openDocument(item);
export { $, home, menu, viewer, dialog, load, button, icon, message, pending };

export function displayPath(path) {
  return path.replace(/^\\\\\?\\UNC\\/i, "\\\\").replace(/^\\\\\?\\/, "");
}
export function fileInfo(item, count) {
  message("File info", "", Info);
  const info = document.createElement("dl");
  $("#detail").append(info);
  function row(label, value) {
    const name = document.createElement("dt"),
      data = document.createElement("dd");
    name.textContent = label;
    data.textContent = value;
    info.append(name, data);
    return data;
  }
  row("Name", item.name);
  if (item.id.startsWith("file:")) {
    const path = displayPath(item.id.slice(5));
    row("Folder path", path.slice(0, -item.name.length));
  } else if (item.folder) row("Folder", item.folder);
  row(
    "Type",
    item.pdf
      ? "PDF document"
      : item.name.split(".").pop().toUpperCase() + " image",
  );
  const units = ["bytes", "KB", "MB", "GB", "TB"];
  const unit = Math.min(
    units.length - 1,
    Math.floor(Math.log2(Math.max(1, item.size)) / 10),
  );
  const exact = item.size.toLocaleString() + " bytes";
  row(
    "Size",
    unit
      ? (item.size / 1024 ** unit).toLocaleString(undefined, {
          maximumFractionDigits: 2,
        }) +
          " " +
          units[unit]
      : exact,
  ).title = exact;
  const date = new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  });
  if (item.created) row("Created", date.format(item.created));
  if (item.modified) row("Modified", date.format(item.modified));
  if (!item.pdf) return;
  const pages = row("Pages", count ?? "Counting...");
  if (!count)
    load(item).then(
      (doc) => {
        pages.textContent = doc.count;
        doc.close();
      },
      () => (pages.textContent = "Unavailable"),
    );
}
