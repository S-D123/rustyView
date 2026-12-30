import { createRoot } from "react-dom/client";
import {
  GlassButton,
  GlassButtonGroup,
  GlassButtonGroupItem,
  GlassTabs,
} from "@/components/liquid-glass";
import { Switch } from "@/components/liquid-glass/controls/Switch";
import { GlassToaster, toast } from "@/components/liquid-glass/glass-toast";
import { $, dialog } from "./dom.js";
import styles from "./glass.css?inline";

export { toast };
const mounts = [];
function mount(nodes, render, list = mounts) {
  const host = document.createElement("div");
  host.className = "glass-control";
  nodes[0].before(host);
  nodes.forEach((node) => (node.hidden = true));
  const root = createRoot(host);
  const update = () => root.render(render());
  const observer = new MutationObserver(update);
  for (const node of nodes)
    observer.observe(node, {
      attributes: true,
      subtree: true,
      childList: true,
    });
  update();
  list.push(() => {
    observer.disconnect();
    root.unmount();
    host.remove();
    nodes.forEach((node) => (node.hidden = false));
  });
}
function glyph(button) {
  const svg = button.querySelector("svg");
  return svg ? (
    <span
      ref={(node) => {
        if (node) node.replaceChildren(svg.cloneNode(true));
      }}
    />
  ) : null;
}
function tabs(id, label) {
  const group = $(id),
    buttons = [...group.children];
  const options = buttons.map((b, i) => ({
    value: String(i),
    label: b.textContent.trim() || glyph(b),
    "aria-label": b.title || b.textContent.trim(),
  }));
  mount([group], () => (
    <GlassTabs
      aria-label={label}
      options={options}
      value={String(
        buttons.findIndex((b) => b.matches('[aria-pressed="true"]')),
      )}
      onValueChange={(i) => buttons[i].click()}
    />
  ));
}
function toolbar(label, buttons) {
  mount(buttons, () => (
    <GlassButtonGroup aria-label={label}>
      {buttons.map((b, i) => (
        <GlassButtonGroupItem
          key={i}
          aria-label={b.title}
          title={b.title}
          disabled={b.disabled}
          aria-pressed={b.getAttribute("aria-pressed") ?? undefined}
          className={
            b.getAttribute("aria-pressed") === "true"
              ? "text-orange-600 dark:text-orange-300"
              : ""
          }
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => b.click()}
        >
          {glyph(b) || b.textContent}
        </GlassButtonGroupItem>
      ))}
    </GlassButtonGroup>
  ));
}
const switches = [];
function clearSwitches() {
  switches.splice(0).forEach((remove) => remove());
}
export function settings() {
  if (!mounts.length) return;
  clearSwitches();
  for (const input of document.querySelectorAll(
    '#detail input[role="switch"]',
  )) {
    const row = input.closest("label");
    const label = row.firstElementChild.firstChild.textContent;
    input.toggleAttribute("checked", input.checked);
    mount(
      [row],
      () => (
        <Switch
          label={label}
          description={row.querySelector("small")?.textContent}
          labelSide="left"
          color="#e95123"
          checked={input.checked}
          onChange={(value) => {
            input.checked = value;
            input.dispatchEvent(new Event("change"));
            if (input.isConnected) input.toggleAttribute("checked", value);
          }}
        />
      ),
      switches,
    );
  }
}
export function enable() {
  if (mounts.length) return;
  document.documentElement.classList.add("glass");
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  root.render(
    <>
      <style>{styles}</style>
      <GlassToaster side="bottom" align="end" gather={false} />
    </>,
  );
  mounts.push(() => {
    root.unmount();
    host.remove();
  });
  tabs("#filters", "File types");
  tabs("#views", "View");
  for (const id of ["#open", "#saveAs", "#save"]) {
    const b = $(id);
    mount([b], () => (
      <GlassButton
        disabled={b.disabled}
        onClick={() => b.click()}
        material={id === "#saveAs" ? "clear" : "tinted"}
        icon={glyph(b)}
        iconPosition="start"
        className={id === "#saveAs" ? "" : "bg-orange-600 text-white"}
      >
        {b.textContent.trim()}
      </GlassButton>
    ));
  }
  toolbar(
    "Document",
    ["#autoFade", "#info", "#find", "#rotate", "#invert"].map($),
  );
  toolbar("Zoom", ["#minus", "#zoom", "#plus"].map($));
  const tools = [...document.querySelectorAll("#tools > button")];
  toolbar("Drawing", tools.slice(0, 3));
  toolbar("Annotations", tools.slice(3, 6));
  toolbar("Editing", tools.slice(6, 10));
  toolbar("Pages", tools.slice(10));
  dialog.addEventListener("close", clearSwitches);
  if (dialog.open && $("#dialog-title").textContent === "Settings") settings();
}
export function disable() {
  dialog.removeEventListener("close", clearSwitches);
  clearSwitches();
  mounts.splice(0).forEach((remove) => remove());
  document.documentElement.classList.remove("glass");
}
