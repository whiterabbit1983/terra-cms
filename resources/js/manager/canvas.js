// Work only on a detached page buffer; never add editing controls to public responses.
async function editCanvas(page) {
  const original = JSON.stringify(page);
  const preview = structuredClone(site);
  const marker = "terra" + crypto.randomUUID().replaceAll("-", "");
  const hidden = role === "admin" ? [] : formFor(page)?.hidden || [];
  const editable = new Map();
  const staged = structuredClone(page);
  const raw = preview.templates[page.template];
  if (preview.element_files?.["templates:" + page.template])
    throw Error("@@use_the_standard_editor_for_file_templates@@");
  preview.templates[page.template] = raw.replace(
    /\[\[\*([a-zA-Z0-9_-]+)\]\]/g,
    (tag, k) => {
      const name = k === "pagetitle" ? "title" : k;
      if (!["title", "content"].includes(name)) {
        const tv = Object.hasOwn(site.variables, k) && site.variables[k];
        if (
          !tv ||
          (tv.template && tv.template !== page.template) ||
          hidden.includes("tv:" + k) ||
          ![
            "text",
            "textarea",
            "number",
            "date",
            "color",
            "time",
            "select",
            "multiselect",
            "radio",
            "checkbox",
            "resource",
            "custom",
          ].includes(tv.kind)
        )
          return tag;
      } else if (hidden.includes(name)) return tag;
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
  status.textContent = "@@loading@@…";
  const edits = new Map();
  frame.onload = () => {
    const doc = frame.contentDocument;
    if (!doc || !view.open) return;
    doc.addEventListener(
      "click",
      (e) => {
        if (e.target.closest("a,button,form")) e.preventDefault();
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
      if (!["title", "content"].includes(name)) {
        const control = tvControl(staged, name, site.variables[name], () => {
          edits.set("tv:" + name, staged.fields[name]);
          apply.disabled = false;
        });
        control.setAttribute("aria-label", name);
        control.dataset.canvasTv = name;
        node.replaceChildren(control);
        continue;
      }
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
      ? "@@edit_the_highlighted_regions@@. @@edited_text_will_become@@ HTML."
      : "@@no_editable_fields_in_the_template_body@@";
  };
  apply.onclick = guarded(async () => {
    if (
      !view.open ||
      !site.pages.includes(page) ||
      JSON.stringify(page) !== original
    )
      throw Error("@@page_changed@@");
    if (edits.has("title") && !edits.get("title").trim())
      throw Error("@@enter_a_title_2@@");
    if (edits.has("content")) page.content = edits.get("content");
    if (edits.has("title")) page.title = edits.get("title");
    for (const [k, v] of edits)
      if (k.startsWith("tv:")) page.fields[k.slice(3)] = v;
    view.close();
    changed();
    draw();
    statusText("@@layout_copied_to_editor@@. @@review_and_save_the_page@@.");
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
