import { chromium } from "playwright-core";
import assert from "node:assert/strict";
const browser = await chromium.launch({ channel: "chrome" });
try {
  const p = await browser.newPage({
    viewport: { width: 1120, height: 780 },
    colorScheme: "dark",
  });
  p.setDefaultTimeout(90000);
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  await p.goto(process.env.TEST_URL || "http://localhost:1420");
  await p.click("#settings");
  const toggle = p.getByRole("switch", { name: /Liquid Glass/ });
  assert.equal(await toggle.isChecked(), false);
  await p.getByRole("spinbutton").fill("0");
  await toggle.click();
  await p.waitForSelector("#detail .glass-control");
  await p.click("#close");
  await p.reload({ waitUntil: "domcontentloaded" });
  await p.waitForSelector(".glass #home .glass-control");
  await p.locator("article.pdf").first().click();
  await p.waitForSelector(".sheet");
  await p.locator('#editor .glass-control [title="Rotate clockwise"]').click();
  await Promise.all([
    p.waitForEvent("download"),
    p.getByRole("button", { name: "Save", exact: true }).click(),
  ]);
  const toast = p.locator("[data-glass-toast]").first();
  await toast.waitFor();
  assert.equal(await p.locator("dialog[open]").count(), 0);
  const box = await toast.boundingBox();
  assert.ok(box.x > 560 && box.y > 390);
  await p.mouse.move(180, 180);
  await p.click("#back");
  await p.click("#settings");
  await toggle.click();
  await p.waitForSelector(".glass-control", { state: "detached" });
  assert.equal(await toggle.isChecked(), false);
  await p.click("#close");
  assert.ok(await p.isVisible("#open"));
  assert.deepEqual(errors, []);
  console.log("Glass smoke passed");
} finally {
  await browser.close();
}
