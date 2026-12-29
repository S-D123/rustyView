import {
  createElement,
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
function message(title, detail) {
  menu.hidePopover();
  $("h2").textContent = title;
  $("#detail").textContent = detail;
  dialog.showModal();
}
dialog.onclose = () => {
  if (!dialog.open) $("#detail").replaceChildren();
};
$("#close").onclick = () => dialog.close();
const pending = (name) =>
  message(name, "Planned for a later module. Your files are unchanged.");
const load = async (item) => (await import("./render.js")).openDocument(item);
export { $, home, menu, viewer, dialog, load, button, icon, message, pending };
