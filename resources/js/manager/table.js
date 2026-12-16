const $ = (s) => document.querySelector(s);
let filtersCurrent = true;
let version,
  offset = 0,
  serial = 0,
  filter = {};
async function api(url, data) {
  const r = await fetch(
    "/admin/v1/" + url,
    data === undefined
      ? {}
      : {
          method: "POST",
          headers: {
            "X-CSRF-TOKEN": token,
            "Content-Type": "application/json",
          },
          body: JSON.stringify(data),
        },
  );
  if (!r.ok)
    throw Error(
      r.status === 409
        ? "@@version_changed@@. @@refresh_list@@."
        : (await r.text()).slice(0, 200) || "@@error@@ " + r.status,
    );
  return r.json();
}
function message(e) {
  $("#status").textContent = e.message;
}
function criteria() {
  const flag = (id) => ($(id).value === "" ? undefined : $(id).value === "1");
  return {
    q: $("#q").value,
    body: $("#body").checked,
    tv: $("#tv").value,
    value: $("#value").value,
    sort: [$("#sort1").value, $("#sort2").value].filter(Boolean),
    parent: $("#parent").valueAsNumber,
    template: $("#template").value,
    published: flag("#published"),
    menu: flag("#menu"),
  };
}
async function load(start = 0) {
  discard();
  $("#bulk").hidden = true;
  const seq = ++serial;
  try {
    const result = await api("table", {
      version,
      offset: start,
      limit: 25,
      filter,
    });
    if (seq !== serial) return;
    version = result.version;
    $("#tasks").hidden = $("#trash").hidden = !result.admin;
    if ($("#trash").open) trashPage(0);
    $("#bulk").hidden =
      !result.admin || !result.total || result.total > 256 || !filtersCurrent;
    offset = start;
    $("#rows").replaceChildren();
    for (const p of result.pages) {
      const row = $("#rows").insertRow();
      row.insertCell().textContent = p.id;
      const a = document.createElement("a");
      a.href = "/admin?workspace#" + p.id;
      a.textContent = p.title;
      a.onclick = (e) => {
        e.preventDefault();
        openDocument(p.id).catch(message);
      };
      row.insertCell().append(a);
      for (const value of [p.slug, p.template, p.published ? "@@yes@@" : "@@no@@"])
        row.insertCell().textContent = value;
    }
    $("#prev").disabled = !offset;
    $("#next").disabled = offset + 25 >= result.total;
    $("#status").textContent =
      "@@found@@: " +
      result.total +
      " · " +
      (result.pages.length ? start + 1 : 0) +
      "–" +
      (start + result.pages.length) +
      " · v" +
      version;
  } catch (e) {
    if (seq === serial) message(e);
  }
}
$("#prev").onclick = () => load(offset - 25);
$("#next").onclick = () => load(offset + 25);
$("#reload").onclick = () => {
  version = undefined;
  load();
};
$("#filters").onsubmit = (e) => {
  e.preventDefault();
  filter = criteria();
  filtersCurrent = true;
  load();
};
for (const el of [$("#sort1"), $("#sort2")]) {
  el.add(new Option("@@tree_order@@", ""));
  for (const [k, v] of Object.entries({
    id: "ID",
    title: "@@title_3@@",
    slug: "@@address_2@@",
    template: "@@template@@",
    parent: "@@parent@@",
    published: "@@publication@@",
  })) {
    el.add(new Option(v + " ↑", k));
    el.add(new Option(v + " ↓", "-" + k));
  }
}
const editor = $("#editor"),
  pending = new Set();
let current,
  busy = false;
$("#incoming").onclick = async () => {
  const page = current;
  try {
    const [result, sources] = await Promise.all(
      ["incoming", "references"].map((url) =>
        api(url, { version, id: page.id }),
      ),
    );
    if (page === current && version === result.version)
      $("#refs").textContent =
        "@@total@@: " +
        result.total +
        " · " +
        result.rows
          .map(([id, type]) => "#" + id + " (" + type + ")")
          .join(", ") +
        " · @@in_text@@: " +
        sources.total +
        " " +
        sources.rows.join(", ");
  } catch (e) {
    $("#feedback").textContent = e.message;
  }
};
async function openDocument(id) {
  $("#incoming").hidden = $("#tasks").hidden;
  $("#refs").textContent = "";
  const data = await api("pages/" + id);
  if (data.version !== version || editor.open) throw Error("@@refresh_list@@");
  current = data.page;
  $("#feedback").textContent = data.editable ? "" : "@@read_only@@";
  $("#heading").textContent = "#" + id + " · " + current.title;
  $("#full").href = "/admin?workspace#" + id;
  for (const el of $("#document").elements)
    if (el.name) {
      if (el.type === "checkbox") el.checked = current[el.name];
      else el.value = current[el.name] ?? "";
    }
  $("#tvEdit").reset();
  $("#blockFields").replaceChildren();
  $("#blockRows").replaceChildren();
  showLocal();
  for (const el of $("#seo").elements)
    if (el.name) {
      if (el.type === "checkbox") el.checked = !!current.seo[el.name];
      else el.value = current.seo[el.name] ?? "";
    }
  sourceSeq++;
  $("#sources").open = false;
  $("#sourceText").textContent = "";
  $("#keys").replaceChildren();
  for (const el of editor.querySelectorAll(
    "form input,form textarea,form button",
  ))
    el.disabled = !data.editable;
  clearProof();
  pending.clear();
  editor.showModal();
}
async function submit(form, patch) {
  if (busy) return;
  busy = true;
  for (const el of form.elements) el.disabled = true;
  try {
    const v = await api("document", { version, id: current.id, patch });
    version = v;
    pending.delete(form);
    if (patch.section === "tv") {
      if (patch.value === null) delete current.fields[patch.name];
      else current.fields = { ...current.fields, [patch.name]: patch.value };
      showLocal();
    }
    $("#feedback").textContent = "@@saved@@ · v" + v;
    await load(offset);
  } finally {
    for (const el of form.elements) el.disabled = false;
    busy = false;
  }
}
for (const form of editor.querySelectorAll("form")) {
  form.oninput = () => pending.add(form);
  form.onsubmit = async (e) => {
    e.preventDefault();
    try {
      const patch = { section: form.id };
      for (const el of form.elements)
        if (el.name)
          patch[el.name] =
            el.type === "checkbox"
              ? el.checked
              : el.type === "number"
                ? el.valueAsNumber
                : el.value;
      if (form.id === "tvEdit") {
        patch.section = "tv";
        patch.name = $("#tvKey").value;
        patch.value = $("#resetTV").checked ? null : $("#tvValue").value;
      }
      await submit(form, patch);
    } catch (e) {
      $("#feedback").textContent = e.message;
    }
  };
}
let proofSeq = 0;
function clearProof() {
  proofSeq++;
  $("#proofArea").replaceChildren();
}
$("#document").addEventListener("input", clearProof);
for (const button of document.querySelectorAll("[data-mark]"))
  button.onclick = () => {
    const field = $("#document").elements.content,
      mark = button.dataset.mark;
    field.setRangeText(
      mark + field.value.slice(field.selectionStart, field.selectionEnd) + mark,
      field.selectionStart,
      field.selectionEnd,
      "select",
    );
    field.dispatchEvent(new Event("input", { bubbles: true }));
    field.focus();
  };
$("#proof").onclick = async () => {
  clearProof();
  const seq = proofSeq,
    fields = $("#document").elements;
  try {
    const result = await api("proof", {
      version,
      id: current.id,
      title: fields.title.value,
      content: fields.content.value,
    });
    if (seq !== proofSeq || !editor.open) return;
    const frame = document.createElement("iframe");
    frame.title = "@@preview@@";
    frame.setAttribute("sandbox", "");
    frame.width = "100%";
    frame.height = "320";
    frame.srcdoc = result.html;
    $("#proofArea").append(frame);
  } catch (e) {
    $("#feedback").textContent = e.message;
  }
};
function closeEditor() {
  if (!busy && (!pending.size || confirm("@@discard_unsaved_changes@@?")))
    editor.close();
}
editor.oncancel = (e) => {
  e.preventDefault();
  closeEditor();
};
$("#close").onclick = closeEditor;
window.onbeforeunload = (e) => {
  if (editor.open && pending.size) {
    e.preventDefault();
    e.returnValue = true;
  }
};
function showLocal() {
  $("#local").textContent = JSON.stringify(current.fields, null, 2);
}
let compositionSeq = 0;
function clearRows() {
  clearProof();
  compositionSeq++;
  $("#blockRows").replaceChildren();
}
$("#tvKey").oninput =
  $("#tvValue").oninput =
  $("#resetTV").onchange =
    clearRows;
async function editShared(name, kinds) {
  if (busy || pending.size) {
    $("#feedback").textContent = "@@save_changes_first@@";
    return;
  }
  const page = current,
    field = $("#tvKey").value,
    v = version;
  try {
    const item = await api("composition", {
      version: v,
      id: page.id,
      field,
      library: name,
    });
    if (
      page !== current ||
      version !== v ||
      busy ||
      pending.size ||
      !editor.open ||
      $("#tvKey").value !== field
    )
      return;
    const dialog = document.createElement("dialog"),
      box = document.createElement("div"),
      source = document.createElement("textarea"),
      title = document.createElement("h3"),
      notice = document.createElement("p"),
      save = document.createElement("button"),
      close = document.createElement("button");
    dialog.id = "sharedDialog";
    title.textContent = "@@shared_set@@ · " + name;
    source.value = JSON.stringify(item.rows);
    source.hidden = true;
    save.textContent = "@@review_changes@@";
    close.textContent = "@@close@@";
    dialog.append(title, box, notice, save, close);
    const initial = source.value;
    dialog.oncancel = (e) => {
      e.preventDefault();
      close.click();
    };
    close.onclick = () => {
      if (source.value === initial || confirm("@@discard_set_changes@@?"))
        dialog.close();
    };
    dialog.onclose = () => dialog.remove();
    editRows(kinds, [], { box, source });
    save.onclick = async () => {
      const payload = { version: v, field, name, data: source.value };
      dialog.inert = true;
      try {
        const plan = await api("shared", payload);
        if (
          !confirm(
            "@@edit_shared_set_across_all_publications@@? @@direct_references@@: " +
              plan.direct,
          )
        )
          return;
        version = await api("shared", { ...payload, approval: plan.approval });
        dialog.close();
        clearProof();
        await load(offset);
        $("#feedback").textContent = "@@shared_set_saved@@";
      } catch (e) {
        notice.textContent = e.message;
      } finally {
        dialog.inert = false;
      }
    };
    document.body.append(dialog);
    dialog.showModal();
  } catch (e) {
    $("#feedback").textContent = e.message;
  }
}
function editRows(kinds, library, shared) {
  const box = shared?.box ?? $("#blockRows"),
    source = shared?.source ?? $("#tvValue");
  const rows = JSON.parse(source.value || "[]");
  if (
    !Array.isArray(rows) ||
    rows.some((r) => !r || typeof r.type !== "string")
  )
    throw Error("@@check_2@@ JSON");
  const fields = new Map([
    ["heading", ["text"]],
    ["paragraph", ["text"]],
    ["quote", ["text"]],
    ["image", ["photo", "alt"]],
    ...kinds.map((k) => [k.name, k.keys]),
  ]);
  const names = {
    heading: "@@title@@",
    paragraph: "@@paragraph@@",
    quote: "@@quote@@",
    image: "@@picture@@",
  };
  function sync() {
    clearProof();
    source.value = JSON.stringify(rows);
    if (!shared) pending.add($("#tvEdit"));
  }
  function button(parent, label, callback) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = label;
    btn.onclick = () => {
      callback();
      sync();
      draw();
    };
    parent.append(btn);
  }
  function draw() {
    box.replaceChildren();
    function render(parent, items, depth, propagate) {
      const changed = () => {
        propagate();
        sync();
      };
      function control(target, text, fn) {
        button(target, text, () => {
          fn();
          propagate();
        });
      }
      for (const [type, keys] of fields)
        control(
          parent,
          "+ " + (Object.hasOwn(names, type) ? names[type] : type),
          () =>
            items.push(
              Object.fromEntries([["type", type], ...keys.map((k) => [k, ""])]),
            ),
        );
      if (depth < 2) {
        for (const [type, title] of [
          ["@section", "@@section@@"],
          ["@container", "@@container_2@@"],
        ])
          control(parent, "+ " + title, () =>
            items.push({ type, children: "[]" }),
          );
        control(parent, "+ @@columns@@", () =>
          items.push({ type: "columns", left: "[]", right: "[]" }),
        );
      }
      items.forEach((row, i) => {
        const group = document.createElement("fieldset"),
          legend = document.createElement("legend");
        legend.textContent = i + 1 + " · " + row.type;
        group.append(legend);
        if (i)
          control(
            group,
            "↑",
            () => ([items[i], items[i - 1]] = [items[i - 1], row]),
          );
        if (i + 1 < items.length)
          control(
            group,
            "↓",
            () => ([items[i], items[i + 1]] = [items[i + 1], row]),
          );
        control(group, "@@delete@@", () => items.splice(i, 1));
        control(group, "@@copy_3@@", () => items.splice(i + 1, 0, { ...row }));
        if (row.type === "@shared" && depth === 0) {
          const detach = document.createElement("button");
          detach.type = "button";
          detach.textContent = "@@unlink@@";
          detach.onclick = async () => {
            const v = version,
              page = current;
            try {
              const copy = await api("composition", {
                version: v,
                id: page.id,
                field: $("#tvKey").value,
                library: row.name,
              });
              if (
                !detach.isConnected ||
                current !== page ||
                busy ||
                version !== v ||
                copy.version !== v
              )
                return;
              items.splice(i, 1, ...copy.rows);
              changed();
              draw();
            } catch (e) {
              $("#feedback").textContent = e.message;
            }
          };
          group.append(detach);
        }
        const nested =
          row.type === "columns"
            ? ["left", "right", "third"].filter((k) => Object.hasOwn(row, k))
            : ["@container", "@section"].includes(row.type)
              ? ["children"]
              : [];
        if (nested.length && depth < 2) {
          if (row.type !== "columns") {
            for (const [key, name, values] of [
              ["padding", "@@spacing_2@@", ["small", "medium", "large"]],
              ["width", "@@width@@", ["article", "wide"]],
              ["align", "@@alignment@@", ["left", "center", "right"]],
              ["phone", "@@phone@@", ["hide"]],
              ["tablet", "@@tablet@@", ["hide"]],
              ["desktop", "@@desktop@@", ["hide"]],
            ]) {
              const label = document.createElement("label"),
                select = document.createElement("select");
              label.textContent = name;
              select.dataset.style = key;
              select.add(new Option("@@default@@", ""));
              for (const value of values)
                select.add(
                  new Option(value === "hide" ? "@@hide@@" : value, value),
                );
              select.value = row[key] || "";
              select.onchange = () => {
                if (select.value) row[key] = select.value;
                else delete row[key];
                changed();
              };
              label.append(select);
              group.append(label);
            }
            const color = document.createElement("input");
            color.type = "color";
            color.value = row.background || "#ffffff";
            color.setAttribute("aria-label", "@@background@@");
            color.oninput = () => {
              row.background = color.value;
              changed();
            };
            group.append(color);
            control(group, "@@no_background@@", () => delete row.background);
          }
          for (const key of nested) {
            const section = document.createElement("details"),
              title = document.createElement("summary");
            title.textContent = key;
            section.open = true;
            section.append(title);
            group.append(section);
            const children = JSON.parse(row[key]);
            render(section, children, depth + 1, () => {
              row[key] = JSON.stringify(children);
              propagate();
            });
          }
        } else if (fields.has(row.type)) {
          for (const key of fields.get(row.type)) {
            const label = document.createElement("label"),
              el = document.createElement("textarea");
            label.textContent = key;
            el.rows = 2;
            el.value = Object.hasOwn(row, key) ? row[key] : "";
            el.oninput = () => {
              row[key] = el.value;
              changed();
            };
            label.append(el);
            group.append(label);
          }
        } else group.append("@@linked_block@@: " + (row.name || row.type));
        parent.append(group);
      });
    }
    render(box, rows, 0, () => {});
    if (shared) return;
    for (const name of library) {
      button(box, "@@link@@: " + name, () =>
        rows.push({ type: "@shared", name }),
      );
      if (!$("#tasks").hidden) {
        const edit = document.createElement("button");
        edit.type = "button";
        edit.dataset.shared = name;
        edit.textContent = "@@edit_shared_set@@: " + name;
        edit.onclick = () => editShared(name, kinds);
        box.append(edit);
      }
    }
    const proof = document.createElement("button");
    proof.type = "button";
    proof.id = "blockProof";
    proof.textContent = "@@block_preview@@";
    proof.onclick = async () => {
      clearProof();
      const seq = proofSeq;
      try {
        const result = await api("proof", {
          version,
          id: current.id,
          title: $("#document").elements.title.value,
          content: $("#document").elements.content.value,
          blocks: [$("#tvKey").value, source.value],
        });
        if (seq !== proofSeq || !editor.open || !proof.isConnected) return;
        const frame = document.createElement("iframe");
        frame.title = "@@layout@@";
        frame.setAttribute("sandbox", "");
        frame.width = "100%";
        frame.height = "400";
        frame.srcdoc = result.html;
        $("#proofArea").append(frame);
        frame.scrollIntoView();
      } catch (e) {
        $("#feedback").textContent = e.message;
      }
    };
    if (!$("#tasks").hidden) box.append(proof);
  }
  draw();
}
$("#tvKey").onchange = () => {
  clearRows();
  const name = $("#tvKey").value;
  $("#tvValue").value = Object.hasOwn(current.fields, name)
    ? current.fields[name]
    : "";
  $("#resetTV").checked = false;
};
$("#blockLoad").onclick = async () => {
  const page = current,
    v = version,
    box = $("#blockFields");
  try {
    const schema = await api("blocks/" + page.id);
    if (!editor.open || current !== page || busy) return;
    if (schema.version !== version || v !== version)
      throw Error("@@refresh_list@@");
    box.replaceChildren();
    for (const [key, kinds] of Object.entries(schema.fields)) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.textContent = key;
      btn.onclick = async () => {
        if (pending.has($("#tvEdit")) && !confirm("@@replace_edits@@ TV?"))
          return;
        const seq = ++compositionSeq;
        try {
          const data = await api("composition", {
            version,
            id: page.id,
            field: key,
          });
          if (
            !editor.open ||
            current !== page ||
            seq !== compositionSeq ||
            busy ||
            data.version !== version
          )
            return;
          $("#tvKey").value = key;
          $("#tvKey").onchange();
          pending.delete($("#tvEdit"));
          $("#tvValue").value = JSON.stringify(data.rows);
          editRows(kinds, data.library);
        } catch (e) {
          $("#feedback").textContent = e.message;
        }
      };
      box.append(btn);
    }
    if (!box.childElementCount) box.textContent = "@@no_block_fields@@";
  } catch (e) {
    $("#feedback").textContent = e.message;
  }
};
let sourceSeq = 0,
  sourceTerm = "";
async function sources(append = false) {
  const seq = ++sourceSeq;
  if (!append) {
    sourceTerm = $("#sourceQuery").value;
    $("#keys").replaceChildren();
    $("#sourceText").textContent = "";
  }
  try {
    const data = await api("elements", {
      action: "list",
      offset: $("#keys").length,
      query: sourceTerm,
    });
    if (seq !== sourceSeq) return;
    if (data.version !== version) throw Error("@@refresh_list@@");
    for (const key of data.keys) $("#keys").add(new Option(key, key));
    $("#sourceMore").hidden = !data.more;
  } catch (e) {
    $("#sourceText").textContent = e.message;
  }
}
$("#sources").ontoggle = () => {
  if ($("#sources").open) sources();
};
$("#sourceList").onclick = () => sources();
$("#sourceMore").onclick = () => sources(true);
$("#sourceRead").onclick = async () => {
  const seq = ++sourceSeq;
  try {
    const data = await api("elements", {
      action: "read",
      key: $("#keys").value,
    });
    if (seq !== sourceSeq) return;
    if (data.version !== version) throw Error("@@refresh_list@@");
    $("#sourceText").textContent = data.key + "\n" + data.source;
  } catch (e) {
    $("#sourceText").textContent = e.message;
  }
};
for (const [id, op] of [
  ["saveView", "save"],
  ["loadView", "load"],
  ["clearView", "clear"],
]) {
  $("#" + id).onclick = async () => {
    try {
      const data = await api("views", {
        slot: Number($("#slot").value),
        filter: op === "save" ? criteria() : undefined,
        clear: op === "clear",
      });
      if (op !== "load") {
        $("#status").textContent =
          op === "save" ? "@@selection_saved@@" : "@@selection_deleted@@";
        return;
      }
      for (const k of ["parent", "template", "q", "tv", "value"])
        $("#" + k).value = data[k] ?? "";
      for (const k of ["menu", "published"])
        $("#" + k).value = data[k] == null ? "" : Number(data[k]);
      $("#body").checked = data.body;
      $("#sort1").value = data.sort[0] || "";
      $("#sort2").value = data.sort[1] || "";
      filter = data;
      filtersCurrent = true;
      version = undefined;
      await load();
    } catch (e) {
      message(e);
    }
  };
}
let approval,
  reviewSeq = 0;
function discard() {
  approval = null;
  reviewSeq++;
  $("#apply").hidden = $("#enqueue").hidden = true;
  $("#diff").textContent = "";
}
$("#filters").oninput = () => {
  filtersCurrent = false;
  discard();
  $("#bulk").hidden = true;
};
$("#review").oninput = discard;
$("#review").onsubmit = async (e) => {
  e.preventDefault();
  discard();
  const seq = reviewSeq;
  const action = $("#action").value,
    first = $("#first").value;
  const change =
    action === "replace"
      ? { action, find: first, replace: $("#second").value }
      : action === "template"
        ? { action, name: first }
        : action === "undo"
          ? { action }
          : { action: "visibility", hide_search: action === "hide" };
  const request = { version, filter, change, compact: true };
  try {
    const data = await api("grid", request);
    if (seq !== reviewSeq) return;
    $("#diff").textContent = JSON.stringify(data.changes, null, 2);
    approval = { ...request, approval: data.approval };
    $("#apply").hidden = $("#enqueue").hidden = false;
  } catch (err) {
    message(err);
  }
};
$("#apply").onclick = async () => {
  if (!approval) return;
  const request = approval;
  discard();
  try {
    version = await api("grid", request);
    await load();
  } catch (e) {
    message(e);
  }
};
let timer,
  jobSeq = 0;
async function trashAction(id, change, label) {
  const request = { version, ids: [id], change, compact: true };
  try {
    const plan = await api("grid", request);
    if (
      request.version !== version ||
      !confirm(
        label +
          (plan.background ? " @@in_background@@? " : "? ") +
          plan.changes.length +
          "\n" +
          plan.changes.map((p) => "#" + p.id + " " + p.title).join("\n"),
      )
    )
      return;
    if (plan.background) {
      await api("queue", { ...request, approval: plan.approval });
      $("#tasks").open = true;
      tasks();
      return;
    }
    version = await api("grid", { ...request, approval: plan.approval });
    await load();
  } catch (e) {
    message(e);
  }
}
let trashSeq = 0;
async function trashPage(start) {
  const seq = ++trashSeq,
    box = $("#trashRows");
  box.replaceChildren();
  try {
    const result = await api("trash", {
      version,
      q: $("#trashTerm").value,
      parent: $("#trashParent").valueAsNumber || undefined,
      offset: start,
    });
    if (seq !== trashSeq || version !== result.version) return;
    box.append("@@total@@: " + result.total);
    function button(parent, text, fn) {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = text;
      b.onclick = fn;
      parent.append(b);
    }
    for (const p of result.rows) {
      const row = document.createElement("p");
      row.textContent =
        "#" +
        p.id +
        " · " +
        p.title +
        " /" +
        p.slug +
        " · @@parent_2@@ #" +
        p.parent;
      for (const [text, only] of [
        ["@@restore_page@@", true],
        ["@@restore_branch@@", false],
      ])
        button(row, text, () =>
          trashAction(
            p.id,
            { action: "restore", only },
            text + " @@with_previous_publication_settings@@",
          ),
        );
      button(row, "@@delete_permanently_2@@", () =>
        trashAction(
          p.id,
          { action: "purge" },
          "@@permanently_remove_branch_from_trash@@",
        ),
      );
      box.append(row);
    }
    if (start) button(box, "@@back@@", () => trashPage(start - 25));
    if (start + 25 < result.total)
      button(box, "@@next@@", () => trashPage(start + 25));
  } catch (e) {
    message(e);
  }
}
$("#trash").ontoggle = () => {
  if ($("#trash").open) trashPage(0);
};
$("#trashFilter").onsubmit = (e) => {
  e.preventDefault();
  trashPage(0);
};
async function tasks() {
  clearTimeout(timer);
  const seq = ++jobSeq;
  if (!$("#tasks").open) return;
  try {
    const jobs = await api("tasks", {});
    if (seq !== jobSeq) return;
    $("#jobs").replaceChildren();
    const labels = {
      queued: "@@queued@@",
      running: "@@running_2@@",
      done: "@@done@@",
      failed: "@@error@@",
      expired: "@@session_expired_2@@",
      conflict: "@@version_conflict@@",
      cancelled: "@@cancelled_2@@",
      interrupted: "@@interrupted@@",
    };
    let active = false;
    for (const job of jobs) {
      const row = document.createElement("p");
      row.dataset.state = job.state;
      row.append(
        job.id.slice(0, 8) +
          " · v" +
          job.version +
          " · " +
          labels[job.state] +
          " ",
      );
      if (["queued", "running"].includes(job.state)) {
        active = true;
        const progress = document.createElement("progress");
        progress.max = 3;
        progress.value = job.phase;
        row.append(progress, [" @@pending@@", " @@validation@@", " @@confirm_and_save@@"][job.phase]);
      }
      if (job.count != null) {
        row.append(" · @@documents@@: " + job.count);
        if (job.state === "done") row.append(" · v" + (job.version + 1));
      }
      if (job.state === "queued") {
        const b = document.createElement("button");
        b.textContent = "@@cancel_2@@";
        b.onclick = async () => {
          try {
            await api("tasks", { cancel: job.id });
          } catch (e) {
            message(e);
          }
          tasks();
        };
        row.append(b);
      }
      $("#jobs").append(row);
    }
    if (active) timer = setTimeout(tasks, 800);
  } catch (e) {
    message(e);
  }
}
$("#tasks").ontoggle = tasks;
$("#enqueue").onclick = async () => {
  if (!approval) return;
  const data = approval;
  discard();
  try {
    await api("queue", data);
    $("#tasks").open = true;
    tasks();
  } catch (e) {
    message(e);
  }
};
load();
