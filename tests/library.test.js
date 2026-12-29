import test from "node:test";
import assert from "node:assert/strict";
import { samples, visible } from "../ui/src/library.js";
test("folder, type, search and sort work together without changing recents", () => {
  assert.deepEqual(
    visible(samples, "Work", 1, "  S ", 1).map((f) => f.name),
    ["Design Systems.pdf", "Grid Studies.pdf"],
  );
  assert.equal(visible(samples, "Work", 2, "", 0).length, 0);
  assert.equal(visible(samples, "", 0, "", 0)[0].name, "Design Systems.pdf");
});
