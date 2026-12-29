import { chromium } from "playwright-core";
import assert from "node:assert/strict";
import { PDFDocument } from "pdf-lib";
import { readFile } from "node:fs/promises";

const browser = await chromium.launch({ channel: "chrome" });
try {
  const p = await browser.newPage({
    permissions: ["clipboard-read", "clipboard-write"],
    viewport: { width: 1220, height: 840 },
  });
  p.setDefaultTimeout(15000);
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  await p.goto("http://localhost:1420");
  await p.locator("article").first().dblclick();
  const title = p
    .locator('.textLayer[data-page="0"] span')
    .filter({ hasText: /Design/ })
    .first();
  await title.waitFor();
  await title.dblclick();
  await p.click('[title="Copy selection"]');
  assert.equal(
    (await p.evaluate(() => navigator.clipboard.readText())).trim(),
    "Design",
  );
  await p.keyboard.press("Control+f");
  await p.fill("#findText", "Shape");
  await p.locator("#pages mark.current").first().waitFor();
  assert.equal(await p.inputValue("#number"), "3");
  await p.click("#stopFind");
  await p.click('[title="Move page"]');
  await p.fill("#detail input", "1");
  await p.click("#detail button.primary");
  await p.click("#rotate");
  await p.click('[title="Delete page"]');
  assert.equal(await p.textContent("#total"), "/ 3");
  await p.click('[title="Undo"]');
  assert.equal(await p.textContent("#total"), "/ 4");
  await p.click('[title="Redo"]');
  await p.click('[title="Undo"]');
  await p.click("#find");
  await p.fill("#findText", "shape");
  await p.locator("#pages mark.current").first().waitFor();
  assert.equal(await p.inputValue("#number"), "1");
  await p.click("#stopFind");
  await p.setInputFiles("#append", "ui/public/samples/Studio Notes.pdf");
  await p.waitForFunction(
    () => document.querySelector("#total").textContent === "/ 8",
  );
  await p.click("#back");
  await p.locator("dialog[open]").waitFor();
  await p.click("#close");
  const download = async (button) => {
    const [file] = await Promise.all([
      p.waitForEvent("download"),
      p.click(button),
    ]);
    return PDFDocument.load(await readFile(await file.path()));
  };
  await p.click('[title="Split or extract pages"]');
  await p.fill("#detail input", "1-2,5");
  const part = await download("#detail button.primary");
  assert.equal(part.getPageCount(), 3);
  assert.equal(part.getPage(0).getRotation().angle, 90);
  await p.waitForFunction(
    () => document.querySelector("h2").textContent === "Saved",
  );
  await p.click("#close");
  const merged = await download("#saveAs");
  assert.equal(merged.getPageCount(), 8);
  await p.waitForFunction(
    () =>
      document.querySelector("h2").textContent === "Saved" &&
      document.querySelector("dialog").open,
  );
  await p.click("#close");
  assert.equal(await p.textContent("#total"), "/ 8");
  assert.deepEqual(errors, []);
  // Exercise the Android storage path with a stub for native PDF export.
  const mobile = await browser.newPage({ userAgent: "Android" });
  await mobile.goto("http://localhost:1420");
  const copies = await mobile.evaluate(async () => {
    window.isTauri = true;
    window.__TAURI_INTERNALS__ = { invoke: async () => [1, 2, 3] };
    const { savePages, remember, restore } =
      await import("/src/api.js?mobile-test");
    const doc = { id: "test" };
    const parts = [[{ doc, index: 0, turns: 0 }]];
    const {
      files: [copy],
    } = await savePages(doc, parts, "as", { name: "test.pdf" }, "named.pdf");
    await savePages(doc, parts, "save", copy);
    for (let i = 0; i < 101; i++)
      await remember({ id: "recent" + i, opened: Date.now() + i }, 0, 0);
    return (await restore())[1].map((f) => f.name);
  });
  assert.deepEqual(copies, ["named.pdf"]);
  console.log(
    "Selection, clipboard, search, reorder, rotate, delete, undo, redo, merge, split, unsaved changes and Save As passed",
  );
} finally {
  await browser.close();
}
