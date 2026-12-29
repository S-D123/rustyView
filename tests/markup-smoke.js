import { chromium } from "playwright-core";
import assert from "node:assert/strict";
import { PDFDocument, PDFName } from "pdf-lib";
import { readFile, writeFile } from "node:fs/promises";

const pdf = await PDFDocument.create();
const page = pdf.addPage([500, 650]),
  form = pdf.getForm();
form
  .createTextField("Name")
  .addToPage(page, { x: 40, y: 530, width: 240, height: 35 });
form
  .createCheckBox("Approved")
  .addToPage(page, { x: 300, y: 530, width: 20, height: 20 });
const list = form.createDropdown("Team");
list.addOptions(["Red", "Blue"]);
list.addToPage(page, { x: 40, y: 470, width: 180, height: 32 });
const radio = form.createRadioGroup("Size");
radio.addOptionToPage("Large", page, { x: 310, y: 470, width: 20, height: 20 });
const photo = await pdf.embedJpg(
  await readFile("ui/public/samples/1470770841072-f978cf4d019e.jpg"),
);
page.drawImage(photo, { x: 20, y: 30, width: 460, height: 210 });
const path = "target/fields.pdf";
await writeFile(path, await pdf.save());
const browser = await chromium.launch({ channel: "chrome" });
try {
  const p = await browser.newPage({ viewport: { width: 1140, height: 850 } });
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  p.setDefaultTimeout(12000);
  await p.goto("http://localhost:1420");
  await p.click("#settings");
  await p.selectOption("#detail select", "Dark");
  await p.reload();
  assert.equal(await p.locator("html.dark").count(), 1);
  await p.setInputFiles("#picker", path);
  const surface = p.locator(".markup").first();
  await surface.waitFor();
  const drag = async (name, y) => {
    await p.click('[title="' + name + '"]');
    const box = await surface.boundingBox();
    await p.mouse.move(box.x + 50, box.y + y);
    await p.mouse.down();
    await p.mouse.move(box.x + 185, box.y + y + 17, { steps: 6 });
    await p.mouse.up();
  };
  await drag("Highlight", 200);
  await p.click('[title="Eraser"]');
  await p.locator(".markup rect").click();
  assert.equal(await p.locator(".markup rect").count(), 0);
  await p.keyboard.press("h");
  await drag("Highlight", 200);
  await p.click("#plus");
  await p.locator(".markup rect").waitFor();
  await p.click("#zoom");
  await p.locator(".markup rect").waitFor();
  await drag("Pen", 240);
  await drag("Signature", 275);
  await p.keyboard.press("Control+z");
  await p.locator(".markup").waitFor();
  assert.equal(await p.locator(".markup polyline").count(), 1);
  await p.keyboard.press("Control+y");
  await surface.waitFor();
  await p.click('[title="Text"]');
  await surface.click({ position: { x: 80, y: 330 } });
  await p.fill("#detail input", "Review \u2713");
  await p.click("#detail button.primary");
  await p.click('[title="Fill form"]');
  await p.getByLabel("Name", { exact: true }).fill("Taylor");
  await p.getByLabel("Approved").check();
  await p.getByLabel("Team").selectOption("Blue");
  await p.getByLabel("Size").selectOption("Large");
  await p.getByText("Apply", { exact: true }).click();
  const download = async (selector) => {
    const [file] = await Promise.all([
      p.waitForEvent("download"),
      p.click(selector),
    ]);
    const bytes = await readFile(await file.path());
    await p.waitForFunction(
      () =>
        document.querySelector("h2").textContent === "Saved" &&
        document.querySelector("dialog").open,
    );
    await p.click("#close");
    return bytes;
  };
  const saved = await download("#saveAs");
  await writeFile("target/markup.pdf", saved);
  const out = await PDFDocument.load(saved),
    fields = out.getForm();
  assert.equal(fields.getTextField("Name").getText(), "Taylor");
  assert(fields.getCheckBox("Approved").isChecked());
  assert.deepEqual(fields.getDropdown("Team").getSelected(), ["Blue"]);
  assert.equal(fields.getRadioGroup("Size").getSelected(), "Large");
  const annotations = out
    .getPage(0)
    .node.Annots()
    .asArray()
    .map((ref) => out.context.lookup(ref));
  assert.deepEqual(
    annotations.slice(-4).map((a) => a.get(PDFName.of("Subtype")).toString()),
    ["/Highlight", "/Ink", "/Ink", "/FreeText"],
  );
  await p.click('[title="Compress PDF"]');
  await p.waitForSelector("#detail select:enabled");
  await p.selectOption("#detail select", "Small");
  await p.waitForSelector("#detail button:enabled");
  const compressed = await download("#detail button.primary");
  assert(compressed.length < saved.length);
  assert.equal(
    (await PDFDocument.load(compressed))
      .getForm()
      .getTextField("Name")
      .getText(),
    "Taylor",
  );
  for (const [width, height] of [
    [375, 812],
    [812, 375],
  ]) {
    await p.setViewportSize({ width, height });
    await p.waitForTimeout(200);
    assert(
      await p.evaluate(
        () =>
          document.documentElement.scrollWidth <= innerWidth &&
          document.querySelector("#save").getBoundingClientRect().right <=
            innerWidth,
      ),
    );
  }
  assert.deepEqual(errors, []);
  console.log(
    "Annotations, forms, compression, theme and phone layouts passed",
  );
} finally {
  await browser.close();
}
