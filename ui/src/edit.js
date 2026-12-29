export function pageList(doc) {
  return Array.from({ length: doc.count }, (_, index) => ({
    doc,
    index,
    turns: 0,
  }));
}

// Commas select pages within one output. Semicolons start another PDF.
export function splitPlan(input, pages) {
  return input.split(";").map((part) => {
    const group = [];
    for (const token of part.split(",")) {
      const match = /^\s*(\d+)\s*(?:-\s*(\d+))?\s*$/.exec(token);
      if (!match)
        throw Error("Use page numbers and ranges, for example 1-3; 4,6.");
      const from = Number(match[1]),
        to = Number(match[2] ?? from);
      if (from < 1 || from > to || to > pages.length)
        throw Error("Enter a range within the document.");
      for (let n = from; n <= to; n++) group.push(pages[n - 1]);
    }
    return group;
  });
}

export function editHistory(doc) {
  const initial = pageList(doc);
  const states = [initial];
  let index = 0;
  return {
    get pages() {
      return states[index];
    },
    get dirty() {
      return states[index] !== initial;
    },
    get canRedo() {
      return index + 1 < states.length;
    },
    get canUndo() {
      return index > 0;
    },
    undo() {
      if (index) index--;
    },
    redo() {
      if (index + 1 < states.length) index++;
    },
    change(next) {
      if (!next.length) throw Error("A PDF needs at least one page.");
      states.splice(++index, states.length, next);
    },
    rotate(at) {
      const next = states[index].slice();
      next[at] = { ...next[at], turns: (next[at].turns + 1) % 4 };
      this.change(next);
    },
    move(from, to) {
      if (!Number.isInteger(to) || to < 0 || to >= states[index].length)
        throw Error("Choose a valid page number.");
      if (from === to) return;
      const next = states[index].slice();
      next.splice(to, 0, ...next.splice(from, 1));
      this.change(next);
    },
  };
}
