import { chromium } from "playwright-core";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
import { PDFDocument } from "pdf-lib";
const browser = await chromium.launch({ channel: "chrome" });
try {
  const p = await browser.newPage();
  await p.goto("http://localhost:1420");
  async function convert(type, format) {
    await p
      .locator("article." + type)
      .first()
      .click({ button: "right" });
    await p.click('#menu [title="Convert"]');
    await p.selectOption("#detail select", format);
    if (type === "pdf" && format !== "txt") await p.fill("#detail input", "2");
    const [download] = await Promise.all([
      p.waitForEvent("download"),
      p.click("#detail button.primary"),
    ]);
    assert.ok(download.suggestedFilename().endsWith("." + format));
    return readFile(await download.path());
  }
  assert.match((await convert("pdf", "txt")).toString(), /Design/i);
  assert.equal((await convert("pdf", "png")).toString("ascii", 1, 4), "PNG");
  assert.equal((await convert("pdf", "jpg")).readUInt16BE(0), 0xffd8);
  assert.equal(
    (await convert("image", "webp")).toString("ascii", 8, 12),
    "WEBP",
  );
  const doc = await PDFDocument.load(await convert("image", "pdf"));
  assert.equal(doc.getPageCount(), 1);
  console.log("TXT, PNG, JPEG, WebP and PDF conversions passed");
} finally {
  await browser.close();
}
