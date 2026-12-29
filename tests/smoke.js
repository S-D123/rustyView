import { chromium } from "playwright-core";
import assert from "node:assert/strict";
import { mkdirSync } from "node:fs";
mkdirSync("target/screens", { recursive: true });
const browser = await chromium.launch({ channel: "chrome" });
try {
  const p = await browser.newPage({ viewport: { width: 1320, height: 870 } });
  p.setDefaultTimeout(20000);
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  await p.goto("http://localhost:1420");
  await p.locator("article img").first().waitFor();
  await p.evaluate(() => document.fonts.ready);
  await p.screenshot({ path: "target/screens/library.png" });
  const first = p.locator("article").first();
  await first.locator("input").check();
  await p.locator("#actions").waitFor();
  await first.click({ button: "right" });
  assert.equal(await p.locator("#menu button").count(), 8);
  await p.keyboard.press("Escape");
  await first.dblclick();
  await p.waitForFunction(
    () => document.querySelector("#pages canvas")?.width > 300,
  );
  await p.screenshot({ path: "target/screens/view.png" });
  const cached = await p
    .locator('#pages canvas[data-index="0"]')
    .elementHandle();
  await p.click("#rail");
  await p.locator('#thumbs [data-slot="2"] canvas').waitFor();
  await p.click('#thumbs [data-slot="2"]');
  assert.equal(await p.inputValue("#number"), "3");
  await p.click("#plus");
  assert.equal(await p.textContent("#zoom"), "125%");
  await p.click("#zoom");
  await p.click("#rail");
  await p.evaluate(() => document.querySelector("#stage").scrollTo(0, 0));
  await p.waitForFunction(
    () => document.querySelector("#number").value === "1",
  );
  assert.ok(await cached.evaluate((canvas) => canvas.isConnected));
  await p.click("#next");
  await p.locator('#pages canvas[data-index="1"]').waitFor();
  await p.click("#back");
  await first.dblclick();
  await p.locator("#viewer").waitFor();
  assert.equal(await p.inputValue("#number"), "2");
  await p.click("#back");
  await p.getByText("Images", { exact: true }).click();
  await first.dblclick();
  await p.locator('#pages canvas[data-index="0"]').waitFor();
  assert.equal(await p.textContent("#total"), "/ 1");
  await p.click("#back");
  await p.getByText("All files", { exact: true }).click();
  await p.setViewportSize({ width: 390, height: 844 });
  await p.screenshot({ path: "target/screens/phone.png" });
  assert.ok(
    await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
  );
  {
    await p.setInputFiles(
      "#picker",
      process.argv[2] || "ui/public/samples/Alpine Journal.pdf",
    );
    await p.locator('#pages canvas[data-index="0"]').waitFor();
    console.log("Local document", await p.textContent("#total"));
    if (!process.argv[2]) await p.click("#next");
    await p.click("#back");
    await p.reload();
    await p.locator("article").first().dblclick();
    await p.locator('#pages canvas[data-index="0"]').waitFor();
    assert.match(await p.textContent("#title"), /\.pdf$/i);
    if (!process.argv[2]) assert.equal(await p.inputValue("#number"), "2");
    await p.click("#back");
    await p.setInputFiles("#folder", "ui/public/samples");
    await p.locator("article .ready").first().waitFor();
    assert.equal(await p.textContent("h1"), "samples");
    assert.deepEqual(errors, []);
  }
} finally {
  await browser.close();
}
