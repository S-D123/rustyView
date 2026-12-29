import { test } from "node:test";
import assert from "node:assert/strict";
import { editHistory, pageList, splitPlan } from "../ui/src/edit.js";
test("page edits are undoable, preserve originals and split the displayed order", () => {
  const doc = { count: 3 },
    extra = { count: 1 };
  const history = editHistory(doc);
  history.rotate(1);
  history.move(1, 0);
  history.change(history.pages.concat(pageList(extra)));
  const groups = splitPlan("1,3; 2-4", history.pages);
  assert.deepEqual(
    groups.map((group) => group.map((p) => p.index)),
    [
      [1, 2],
      [0, 2, 0],
    ],
  );
  assert.equal(groups[0][0].turns, 1);
  assert.equal(groups[1][2].doc, extra);
  history.undo();
  history.redo();
  assert.equal(history.pages.length, 4);
  history.undo();
  history.rotate(1);
  assert.equal(history.canRedo, false);
  while (history.canUndo) history.undo();
  assert.equal(history.dirty, false);
  assert.deepEqual(history.pages, pageList(doc));
  for (const invalid of ["", "1;", "0", "1-4", "2-1", "1x", "2;;3"])
    assert.throws(() => splitPlan(invalid, history.pages));
  assert.throws(() => history.move(0, 3));
  assert.throws(() => history.change([]));
});
