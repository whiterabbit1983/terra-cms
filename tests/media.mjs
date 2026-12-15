import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
const context = {};
vm.runInNewContext(
  fs.readFileSync(
    new URL("../resources/js/manager/media.js", import.meta.url),
    "utf8",
  ),
  context,
);
const file = {
  id: 10,
  name: "Tea.png",
  alt: "Чай",
  tags: ["цвет:красный"],
  mime: "image/png",
  folder: "Studio/Tea",
};
assert(
  context.mediaMatch(file, "чай #10", "Studio", "цвет:красный", "image/png"),
);
assert(context.mediaMatch(file, "TEA", "/", "", ""));
for (const options of [
  ["", ".", "", ""],
  ["", "Stud", "", ""],
  ["", "", "tea", ""],
  ["", "/", "", "image/jpeg"],
  ["no", "/", "", ""],
])
  assert(!context.mediaMatch(file, ...options));
console.log("Media filters OK");
