import { $, button } from "./dom.js";
import {
  MousePointer2,
  Highlighter,
  Pencil,
  Type,
  Signature,
  Eraser,
} from "lucide";

const ns = "http://www.w3.org/2000/svg";
function draw(layer, mark) {
  const el = document.createElementNS(
    ns,
    mark.kind === "Text"
      ? "text"
      : mark.kind === "Highlight"
        ? "rect"
        : "polyline",
  );
  const [[x, y], end] = mark.points;
  if (mark.kind === "Text") {
    el.textContent = mark.text;
    el.setAttribute("x", x);
    el.setAttribute("y", y);
    el.setAttribute("font-size", mark.size);
    el.setAttribute("fill", mark.color);
  } else if (mark.kind === "Highlight") {
    el.setAttribute("x", Math.min(x, end[0]));
    el.setAttribute("y", Math.min(y, end[1]));
    el.setAttribute("width", Math.abs(x - end[0]));
    el.setAttribute("height", Math.abs(y - end[1]));
    el.setAttribute("fill", "#ffdc00");
    el.setAttribute("opacity", 0.42);
  } else {
    el.setAttribute("points", mark.points.join(" "));
    el.setAttribute("fill", "none");
    el.setAttribute("stroke", mark.color);
    el.setAttribute("stroke-linecap", "round");
    el.setAttribute("stroke-linejoin", "round");
    el.setAttribute("stroke-width", mark.size);
  }
  layer.append(el);
  return el;
}
export function markup(form, change) {
  let tool;
  const tools = $("#tools"),
    color = document.createElement("input");
  color.type = "color";
  color.value = "#2457c5";
  color.title = "Ink and text color";
  color.setAttribute("aria-label", color.title);
  const controls = new Map();
  function select(name) {
    tool = name;
    for (const [label, b] of controls)
      b.setAttribute("aria-pressed", String(name === label));
    $("#pages").dataset.tool = name;
    color.hidden = !["Pen", "Text"].includes(name);
  }
  for (const [name, glyph] of [
    ["Select text", MousePointer2],
    ["Highlight", Highlighter],
    ["Pen", Pencil],
    ["Text", Type],
    ["Signature", Signature],
    ["Eraser", Eraser],
  ]) {
    const b = button(name, glyph, () => select(name), true);
    controls.set(name, b);
    tools.append(b);
  }
  tools.append(color);
  function reset(pdf) {
    select("Select text");
    for (const b of controls.values()) b.disabled = !pdf;
  }
  function mount(sheet, index, page) {
    if (!page.doc.text) return;
    const layer = document.createElementNS(ns, "svg");
    layer.classList.add("markup");
    const h =
      (1000 * parseFloat(sheet.style.height)) / parseFloat(sheet.style.width);
    layer.setAttribute("viewBox", "0 0 1000 " + h);
    const marks = page.marks || [];
    for (const mark of marks) draw(layer, mark);
    sheet.append(layer);
    let active, preview;
    function point(e) {
      const { x, y } = new DOMPoint(e.clientX, e.clientY).matrixTransform(
        layer.getScreenCTM().inverse(),
      );
      return [Math.min(1000, Math.max(0, x)), Math.min(h, Math.max(0, y))];
    }
    layer.onpointerdown = (e) => {
      if (e.button !== 0 || !e.isPrimary || active) return;
      e.preventDefault();
      if (tool === "Eraser") {
        const at = Array.from(layer.children).indexOf(e.target);
        if (at >= 0)
          change(
            index,
            marks.filter((_, n) => n !== at),
          );
        return;
      }
      const p = point(e);
      const mark = {
        kind: tool,
        points: [p, p],
        height: h,
        color: tool === "Signature" ? "#172038" : color.value,
        size: tool === "Text" ? 28 : tool === "Signature" ? 3 : 4,
      };
      if (tool === "Text") {
        form(
          "Text box",
          "Enter text for this position.",
          "",
          "Insert",
          (text) => {
            if (!text.trim()) throw Error("Enter text.");
            change(index, [...marks, { ...mark, text }]);
          },
        );
        return;
      }
      active = mark;
      preview = draw(layer, mark);
      layer.setPointerCapture(e.pointerId);
    };
    layer.onpointermove = (e) => {
      if (!active || !e.isPrimary) return;
      if (active.kind === "Highlight") {
        active.points[1] = point(e);
        preview.remove();
        preview = draw(layer, active);
      } else {
        active.points.push(point(e));
        preview.setAttribute("points", active.points.join(" "));
      }
    };
    layer.onpointerup = (e) => {
      if (!active || !e.isPrimary) return;
      const mark = active;
      active = null;
      if (
        mark.kind === "Highlight" &&
        mark.points[0].some((v, i) => Math.abs(v - mark.points[1][i]) < 1)
      ) {
        preview.remove();
        return;
      }
      change(index, [...marks, mark]);
    };
    layer.onpointercancel = () => {
      preview?.remove();
      active = null;
    };
  }
  return { mount, reset, select };
}
