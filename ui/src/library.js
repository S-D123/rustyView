export const samples = [
  ["Design Systems.pdf", "Work", 3991, null],
  ["Lake Como.jpg", "Photography", 135792, "1470770841072-f978cf4d019e.jpg"],
  ["Annual Report.pdf", "Work", 4534, null],
  ["Studio Notes.pdf", "Personal", 122005, null],
  ["Facade.jpg", "Photography", 86165, "1487958449943-2429e8be8625.jpg"],
  ["Field Guide.pdf", "Personal", 4347, null],
  ["Misty Hills.jpg", "Photography", 101979, "1470071459604-3b5ec3a7fe05.jpg"],
  ["Alpine Journal.pdf", "Personal", 198900, null],
  ["Grid Studies.pdf", "Work", 4149, null],
  ["Road Trip.jpg", "Photography", 247480, "1500530855697-b586d89ba3ee.jpg"],
  ["Architecture.pdf", "Work", 111624, null],
].map(([name, folder, size, path], i) => ({
  name,
  folder,
  size,
  url: "/samples/" + (path || name),
  pdf: !path,
  id: "demo:" + (path || name),
  opened: -i,
}));

export function visible(files, folder, filter, query, sort) {
  const needle = query.trim().toLowerCase();
  const compare = [
    (a, b) => b.opened - a.opened,
    (a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }),
    (a, b) => b.size - a.size,
    (a, b) => (b.modified || 0) - (a.modified || 0),
  ];
  return files
    .filter(
      (f) =>
        (!folder || f.folder === folder) &&
        (!filter || f.pdf === (filter === 1)) &&
        f.name.toLowerCase().includes(needle),
    )
    .sort(compare[sort]);
}
