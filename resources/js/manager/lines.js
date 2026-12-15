function lineChanges(a, b) {
  if (a.length + b.length > 1000000) return null;
  const x = a.split("\n"),
    y = b.split("\n"),
    w = y.length + 1;
  if ((x.length + 1) * w > 1000000) return null;
  const lengths = new Uint32Array((x.length + 1) * w);
  for (let i = x.length - 1; i >= 0; i--)
    for (let j = y.length - 1; j >= 0; j--) {
      const k = i * w + j;
      lengths[k] =
        x[i] === y[j]
          ? 1 + lengths[k + w + 1]
          : Math.max(lengths[k + w], lengths[k + 1]);
    }
  const changes = [];
  let i = 0,
    j = 0;
  while (i < x.length || j < y.length) {
    if (changes.length >= 5000) return null;
    if (i < x.length && j < y.length && x[i] === y[j]) {
      i++;
      j++;
      continue;
    }
    if (
      j === y.length ||
      (i < x.length && lengths[(i + 1) * w + j] >= lengths[i * w + j + 1])
    )
      changes.push(["-", i + 1, x[i++]]);
    else changes.push(["+", j + 1, y[j++]]);
  }
  return changes;
}
function showChanges(target, a, b) {
  target.replaceChildren();
  const changes = lineChanges(a, b);
  if (!changes || !changes.length) {
    target.textContent = changes
      ? "Строки совпадают"
      : "Слишком много строк для подсветки";
    return;
  }
  for (const [sign, n, text] of changes) {
    const line = document.createElement("div");
    line.style.cssText =
      "white-space:pre-wrap;overflow-wrap:anywhere;font-family:monospace;color:#112;background:" +
      (sign === "+" ? "#daf6e1" : "#ffe1df");
    line.textContent = sign + " " + n + " │ " + text;
    target.append(line);
  }
}
