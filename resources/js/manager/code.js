function highlightSource() {
  const lines = $("#numbers"),
    paint = $("#syntax"),
    text = source.value;
  const large = text.length > 200000 || text.split("\n", 10002).length > 10000;
  source.classList.toggle("plain", large || !$("#highlight").checked);
  paint.replaceChildren();
  lines.textContent = large
    ? "…"
    : text
        .split("\n")
        .map((_, i) => i + 1)
        .join("\n");
  if (!source.classList.contains("plain")) {
    let pos = 0;
    const tokens =
      /\[\[[^\]\n]{1,512}\]\]|<\/?[\w:-]+|\/\/[^\n]*|"[^"\n]*"|'[^'\n]*'|\b(?:fn|if|else|let|for|in|return|true|false)\b/g;
    for (const match of text.matchAll(tokens)) {
      if (paint.childElementCount >= 5000) break;
      const item = document.createElement("span"),
        t = match[0];
      item.style.color = t.startsWith("[[")
        ? "#813faf"
        : t.startsWith("<")
          ? "#095eb1"
          : t.startsWith("//")
            ? "#687479"
            : /^["']/.test(t)
              ? "#9a4914"
              : "#005f49";
      item.textContent = t;
      paint.append(text.slice(pos, match.index), item);
      pos = match.index + t.length;
    }
    paint.append(text.slice(pos) + "\n");
  }
  syncSource();
}
function syncSource() {
  $("#syntax").scrollTop = $("#numbers").scrollTop = source.scrollTop;
  $("#syntax").scrollLeft = source.scrollLeft;
}
