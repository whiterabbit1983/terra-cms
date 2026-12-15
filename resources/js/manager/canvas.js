// Work only on a detached page buffer; never add editing controls to public responses.
async function editCanvas(page) {
  const original = JSON.stringify(page);
  const preview = structuredClone(site);
  const marker = "terra" + crypto.randomUUID().replaceAll("-", "");
  const hidden = role === "admin" ? [] : formFor(page)?.hidden || [];
  const editable = new Map();
  const raw = preview.templates[page.template];
  if (preview.element_files?.["templates:" + page.template])
    throw Error("Для файлового шаблона используйте обычный редактор");
  preview.templates[page.template] = raw.replace(
    /\[\[\*([a-zA-Z0-9_-]+)\]\]/g,
    (tag, k) => {
      const name = k === "pagetitle" ? "title" : k;
      if (!["title", "content"].includes(name) || hidden.includes(name))
        return tag;
      editable.set(k, name);
      return "<span data-" + marker + '="' + k + '">' + tag + "</span>";
    },
  );
  const html = await api("preview", { site: preview, id: page.id });
  if (key !== page.id || !site.pages.includes(page)) return;
  const view = $("#canvas"),
    frame = $("#canvasFrame"),
    apply = $("#canvasApply"),
    status = $("#canvasStatus");
  apply.disabled = true;
  status.textContent = "Загрузка…";
  const edits = new Map();
  frame.onload = () => {
    const doc = frame.contentDocument;
    if (!doc || !view.open) return;
    doc.addEventListener(
      "click",
      (e) => {
        if (e.target.closest("a,button,input,form")) e.preventDefault();
      },
      true,
    );
    doc.addEventListener("drop", (e) => e.preventDefault(), true);
    for (const [k, name] of editable) {
      const node = doc.body.querySelector(
        "[data-" + marker + "=" + CSS.escape(k) + "]",
      );
      if (!node) continue;
      node.style.cssText =
        "display:" +
        (name === "content" ? "block" : "inline-block") +
        ";min-width:3em;min-height:1em;outline:2px dashed #008476;outline-offset:3px;cursor:text";
      node.contentEditable = "true";
      node.onpaste = (e) => {
        e.preventDefault();
        doc.execCommand(
          "insertText",
          false,
          e.clipboardData.getData("text/plain"),
        );
      };
      node.oninput = () => {
        edits.set(name, name === "content" ? node.innerHTML : node.textContent);
        apply.disabled = false;
      };
    }
    status.textContent = doc.body.querySelector("[data-" + marker + "]")
      ? "Редактируйте выделенные области. Изменённый текст станет HTML."
      : "Нет доступных полей в теле шаблона";
  };
  apply.onclick = guarded(async () => {
    if (
      !view.open ||
      !site.pages.includes(page) ||
      JSON.stringify(page) !== original
    )
      throw Error("Страница изменилась");
    if (edits.has("title") && !edits.get("title").trim())
      throw Error("Укажите заголовок");
    if (edits.has("content")) page.content = edits.get("content");
    if (edits.has("title")) page.title = edits.get("title");
    view.close();
    changed();
    draw();
    statusText("Макет перенесён в редактор. Проверьте и сохраните страницу.");
  });
  view.onclose = () => {
    frame.onload = null;
    frame.removeAttribute("srcdoc");
  };
  view.showModal();
  frame.srcdoc =
    "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\">" +
    html;
}
