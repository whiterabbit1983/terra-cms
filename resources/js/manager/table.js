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
        ? "Версия изменилась. Обновите список."
        : (await r.text()).slice(0, 200) || "Ошибка " + r.status,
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
      for (const value of [p.slug, p.template, p.published ? "Да" : "Нет"])
        row.insertCell().textContent = value;
    }
    $("#prev").disabled = !offset;
    $("#next").disabled = offset + 25 >= result.total;
    $("#status").textContent =
      "Найдено: " +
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
  el.add(new Option("Порядок дерева", ""));
  for (const [k, v] of Object.entries({
    id: "ID",
    title: "Название",
    slug: "Адрес",
    template: "Шаблон",
    parent: "Родитель",
    published: "Публикация",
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
        "Всего: " +
        result.total +
        " · " +
        result.rows
          .map(([id, type]) => "#" + id + " (" + type + ")")
          .join(", ") +
        " · В текстах: " +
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
  if (data.version !== version || editor.open) throw Error("Обновите список");
  current = data.page;
  $("#feedback").textContent = data.editable ? "" : "Только чтение";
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
    $("#feedback").textContent = "Сохранено · v" + v;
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
    frame.title = "Предпросмотр";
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
  if (!busy && (!pending.size || confirm("Отменить несохранённые изменения?")))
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
    $("#feedback").textContent = "Сначала сохраните изменения";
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
    title.textContent = "Общий набор · " + name;
    source.value = JSON.stringify(item.rows);
    source.hidden = true;
    save.textContent = "Проверить изменения";
    close.textContent = "Закрыть";
    dialog.append(title, box, notice, save, close);
    const initial = source.value;
    dialog.oncancel = (e) => {
      e.preventDefault();
      close.click();
    };
    close.onclick = () => {
      if (source.value === initial || confirm("Отменить правки набора?"))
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
            "Изменить общий набор во всех публикациях? Прямых привязок: " +
              plan.direct,
          )
        )
          return;
        version = await api("shared", { ...payload, approval: plan.approval });
        dialog.close();
        clearProof();
        await load(offset);
        $("#feedback").textContent = "Общий набор сохранён";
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
    throw Error("Проверьте JSON");
  const fields = new Map([
    ["heading", ["text"]],
    ["paragraph", ["text"]],
    ["quote", ["text"]],
    ["image", ["photo", "alt"]],
    ...kinds.map((k) => [k.name, k.keys]),
  ]);
  const names = {
    heading: "Заголовок",
    paragraph: "Абзац",
    quote: "Цитата",
    image: "Картинка",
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
          ["@section", "Секция"],
          ["@container", "Контейнер"],
        ])
          control(parent, "+ " + title, () =>
            items.push({ type, children: "[]" }),
          );
        control(parent, "+ Колонки", () =>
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
        control(group, "Удалить", () => items.splice(i, 1));
        control(group, "Копия", () => items.splice(i + 1, 0, { ...row }));
        if (row.type === "@shared" && depth === 0) {
          const detach = document.createElement("button");
          detach.type = "button";
          detach.textContent = "Отвязать";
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
              ["padding", "Отступ", ["small", "medium", "large"]],
              ["width", "Ширина", ["article", "wide"]],
              ["align", "Выравнивание", ["left", "center", "right"]],
              ["phone", "Телефон", ["hide"]],
              ["tablet", "Планшет", ["hide"]],
              ["desktop", "Компьютер", ["hide"]],
            ]) {
              const label = document.createElement("label"),
                select = document.createElement("select");
              label.textContent = name;
              select.dataset.style = key;
              select.add(new Option("По умолчанию", ""));
              for (const value of values)
                select.add(
                  new Option(value === "hide" ? "Скрыть" : value, value),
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
            color.setAttribute("aria-label", "Фон");
            color.oninput = () => {
              row.background = color.value;
              changed();
            };
            group.append(color);
            control(group, "Без фона", () => delete row.background);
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
        } else group.append("Связанный блок: " + (row.name || row.type));
        parent.append(group);
      });
    }
    render(box, rows, 0, () => {});
    if (shared) return;
    for (const name of library) {
      button(box, "Связать: " + name, () =>
        rows.push({ type: "@shared", name }),
      );
      if (!$("#tasks").hidden) {
        const edit = document.createElement("button");
        edit.type = "button";
        edit.dataset.shared = name;
        edit.textContent = "Править общий набор: " + name;
        edit.onclick = () => editShared(name, kinds);
        box.append(edit);
      }
    }
    const proof = document.createElement("button");
    proof.type = "button";
    proof.id = "blockProof";
    proof.textContent = "Предпросмотр блоков";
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
        frame.title = "Макет";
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
      throw Error("Обновите список");
    box.replaceChildren();
    for (const [key, kinds] of Object.entries(schema.fields)) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.textContent = key;
      btn.onclick = async () => {
        if (pending.has($("#tvEdit")) && !confirm("Заменить изменения TV?"))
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
    if (!box.childElementCount) box.textContent = "Нет полей с блоками";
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
    if (data.version !== version) throw Error("Обновите список");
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
    if (data.version !== version) throw Error("Обновите список");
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
          op === "save" ? "Выборка сохранена" : "Выборка удалена";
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
          "? " +
          plan.changes.length +
          "\n" +
          plan.changes.map((p) => "#" + p.id + " " + p.title).join("\n"),
      )
    )
      return;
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
    box.append("Всего: " + result.total);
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
        " · родитель #" +
        p.parent;
      for (const [text, only] of [
        ["Вернуть страницу", true],
        ["Вернуть ветку", false],
      ])
        button(row, text, () =>
          trashAction(
            p.id,
            { action: "restore", only },
            text + " с прежними настройками публикации",
          ),
        );
      button(row, "Удалить навсегда", () =>
        trashAction(
          p.id,
          { action: "purge" },
          "Удалить ветку без восстановления из корзины",
        ),
      );
      box.append(row);
    }
    if (start) button(box, "Назад", () => trashPage(start - 25));
    if (start + 25 < result.total)
      button(box, "Далее", () => trashPage(start + 25));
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
      queued: "Ожидает",
      running: "Выполняется",
      done: "Готово",
      failed: "Ошибка",
      expired: "Сеанс завершён",
      conflict: "Конфликт версий",
      cancelled: "Отменено",
      interrupted: "Прервано",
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
        row.append(document.createElement("progress"));
      }
      if (job.state === "queued") {
        const b = document.createElement("button");
        b.textContent = "Отменить";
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
