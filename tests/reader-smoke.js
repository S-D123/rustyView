import { chromium } from "playwright-core";
import assert from "node:assert/strict";

const browser = await chromium.launch({ channel: "chrome" });
try {
  const p = await browser.newPage();
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  p.setDefaultTimeout(20000);
  await p.goto("http://localhost:1420");
  const first = p.locator("article.pdf").first();
  await first.click({ button: "right" });
  await p.click('#menu [title="File info"]');
  await p.locator("dd").getByText("4", { exact: true }).waitFor();
  await p.click("#close");
  await first.click();
  await p.click("#info");
  assert.equal(await p.locator("dd").last().innerText(), "4");
  await p.click("#close");
  await p.click("#spread");
  const sheets = p.locator("#pages .sheet");
  await sheets.nth(1).waitFor();
  const [left, right] = await p.evaluate(() =>
    Array.from(document.querySelectorAll("#pages .sheet"), (node) =>
      node.getBoundingClientRect().toJSON(),
    ),
  );
  assert.equal(left.y, right.y);
  assert.ok(right.x >= left.x + left.width);
  await sheets.nth(1).click();
  assert.equal(await p.inputValue("#number"), "2");
  await p.click("#rotate");
  await p.click("#back");
  await p.getByText("Discard edits").click();
  await first.click();
  await p.click("#spread");
  assert.equal(await p.locator("#tabs").count(), 0);
  const wheel = (deltaX, deltaY, ctrlKey = false) =>
    p.dispatchEvent("#stage", "wheel", {
      deltaX,
      deltaY,
      ctrlKey,
      clientX: 500,
      clientY: 350,
    });
  await p.mouse.move(500, 350);
  await p.mouse.wheel(0, 650);
  await p.waitForFunction(
    () => document.querySelector("#number").value === "3",
  );
  assert.equal(await p.textContent("#zoom"), "100%");
  await p.mouse.wheel(0, -200);
  assert.equal(await p.textContent("#zoom"), "100%");
  const session = await p.context().newCDPSession(p);
  await session.send("Input.synthesizePinchGesture", {
    x: 500,
    y: 350,
    scaleFactor: 1.5,
    gestureSourceType: "mouse",
  });
  assert.equal(await p.textContent("#zoom"), "150%");
  assert.equal(await p.evaluate(() => visualViewport.scale), 1);
  await p.click("#zoom");
  await p.keyboard.down("Control");
  await wheel(0, -100, true);
  await p.keyboard.up("Control");
  assert.equal(await p.textContent("#zoom"), "125%");
  await wheel(-120, 0);
  assert.ok(await p.isVisible("#viewer"));
  await p.click("#zoom");
  await wheel(-120, 0);
  await p.click("#settings");
  await p.getByLabel("Open files with one click").uncheck();
  await p.getByLabel("Swipe right").uncheck();
  await p.getByLabel("Hide controls after").fill("1");
  await p.click("#close");
  await first.click();
  assert.ok(await p.isVisible("#home"));
  await first.dblclick();
  await p.locator("#viewer").waitFor();
  await wheel(-120, 0);
  assert.ok(await p.isVisible("#viewer"));
  await p.click("#autoFade");
  assert.equal(await p.getAttribute("#autoFade", "aria-pressed"), "false");
  await p.click("#autoFade");
  assert.equal(await p.getAttribute("#autoFade", "aria-pressed"), "true");
  await p.mouse.move(500, 350);
  const pageWidth = () => p.locator("#pages").evaluate((n) => n.clientWidth);
  const before = await pageWidth();
  await p.waitForFunction(
    () => getComputedStyle(document.querySelector("#editor")).opacity === "0",
  );
  assert.equal((await p.locator("#stage").boundingBox()).y, 0);
  assert.equal(await pageWidth(), before);
  await p.mouse.wheel(0, -120);
  await p.waitForFunction(
    () => getComputedStyle(document.querySelector("#editor")).opacity === "1",
  );
  assert.ok((await p.locator("#stage").boundingBox()).y > 0);
  await p.click("#autoFade");
  for (let i = 0; i < 12; i++) await p.click("#plus");
  await p.locator("#stage").evaluate((el) => (el.scrollLeft = el.scrollWidth));
  const margin = await p.evaluate(() => {
    const el = document.querySelector("#stage");
    const current = Number(document.querySelector("#number").value) - 1;
    const sheet = document.querySelector(
      '#pages [data-slot="' + current + '"] .sheet',
    );
    return (
      el.getBoundingClientRect().right - sheet.getBoundingClientRect().right
    );
  });
  assert.ok(margin < 50 && margin >= 0, "Unexpected right margin " + margin);
  await p.click("#back");
  assert.deepEqual(errors, []);
  console.log("File info, spreads, gestures, settings and idle fade passed");
} finally {
  await browser.close();
}
