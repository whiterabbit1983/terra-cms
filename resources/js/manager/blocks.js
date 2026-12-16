function repeatControl(tv, value, set, depth = 0) {
  const box = document.createElement("div");
  box.className = "repeat";
  let rows;
  const gallery = tv.kind === "gallery",
    blocks = tv.kind === "blocks";
  const types = {
    heading: "@@title@@",
    paragraph: "@@paragraph@@",
    quote: "@@quote@@",
    image: "@@illustration@@",
  };
  const field =
    blocks && Object.keys(site.variables).find((k) => site.variables[k] === tv);
  function saveSet(items) {
    if (items.some((r) => r.type === "@shared"))
      throw Error("@@replace_links_with_copies_first@@");
    const name = prompt(
      "@@name_visible_to_all_staff@@. @@do_not_include_private_data@@.",
    )?.trim();
    if (!name || name in Object.prototype) return;
    const library = (site.block_library ??= {});
    if (
      Object.hasOwn(library, name) &&
      !confirm("@@replace_set@@ «" + name + "»?")
    )
      return;
    library[name] = { field, data: JSON.stringify(items) };
    changed();
    statusText("@@set_added@@. @@save_the_entire_site@@.");
  }
  const sections = new Map();
  if (blocks)
    for (const option of tv.options) {
      const [name, spec] = option.split("=");
      if (spec) {
        types[name] = name;
        sections.set(
          name,
          spec.split(",").map((x) => x.split(":")),
        );
      }
    }
  const columns = (
    blocks
      ? [
          "type",
          "text:textarea",
          "photo:image",
          "widths",
          "alt",
          "left",
          "right",
          "third",
          "children",
          "name",
          "padding",
          "width",
          "align",
          "background",
          "phone",
          "tablet",
          "desktop",
        ]
      : gallery
        ? ["photo:image", "alt", "caption"]
        : tv.options
  ).map((option) => option.split(":"));
  try {
    rows = JSON.parse(value || "[]");
    if (
      !Array.isArray(rows) ||
      rows.some(
        (r) =>
          !r ||
          typeof r !== "object" ||
          Array.isArray(r) ||
          Object.values(r).some((v) => typeof v !== "string"),
      ) ||
      columns.some(([, kind]) => ["repeater", "gallery"].includes(kind))
    )
      throw Error();
  } catch {
    const raw = document.createElement("textarea");
    raw.value = value;
    raw.oninput = () => set(raw.value);
    box.append("@@fix@@ JSON @@or_reset_the_value@@.", raw);
    return box;
  }
  function update() {
    set(JSON.stringify(rows));
    paint();
  }
  function paint() {
    box.replaceChildren();
    const search = document.createElement("input");
    search.type = "search";
    search.placeholder = "@@search_rows@@";
    search.oninput = () => {
      const q = search.value.toLowerCase();
      box
        .querySelectorAll(":scope > fieldset")
        .forEach(
          (el, i) =>
            (el.hidden =
              !Object.values(rows[i]).some((v) =>
                v.toLowerCase().includes(q),
              ) && !!q),
        );
    };
    box.append(search);
    button(box, "@@export_2@@ JSON", () => {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(
        new Blob([JSON.stringify(rows, null, 2)], { type: "application/json" }),
      );
      a.download = "rows.json";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 30000);
    });
    const file = document.createElement("input");
    file.type = "file";
    file.accept = ".json";
    file.onchange = guarded(async () => {
      const f = file.files[0];
      if (!f) return;
      if (f.size > 256000) throw Error("@@file_too_large@@");
      const data = JSON.parse(await f.text());
      if (
        !Array.isArray(data) ||
        data.length + rows.length > 100 ||
        data.some(
          (r) =>
            !r ||
            Array.isArray(r) ||
            typeof r !== "object" ||
            Object.entries(r).some(
              ([k, v]) =>
                typeof v !== "string" ||
                ![...columns, ...(sections.get(r.type) || [])].some(
                  ([name]) => name === k,
                ),
            ),
        )
      )
        throw Error("@@check_size_and_columns@@");
      if (confirm("@@rows_to_add@@: " + data.length + "?")) {
        rows.push(...data);
        update();
      }
    });
    button(box, "@@import@@ JSON", () => file.click());
    const selected = new Set();
    let dragged = null;
    rows.forEach((fields, i) => {
      const card = document.createElement("fieldset");
      const title = document.createElement("legend");
      title.textContent =
        (blocks ? types[fields.type] : "@@row@@") + " " + (i + 1);
      card.append(title);
      if (blocks) {
        title.draggable = true;
        title.style.cursor = "grab";
        title.title = "@@drag_the_block_by_its_heading@@";
        title.ondragstart = (e) => {
          dragged = i;
          e.dataTransfer.setData("text/plain", "block:" + i);
          e.dataTransfer.effectAllowed = "move";
          e.stopPropagation();
        };
        title.ondragend = () => {
          dragged = null;
        };
        card.ondragover = (e) => {
          if (dragged !== null) {
            e.preventDefault();
            e.stopPropagation();
          }
        };
        card.ondrop = (e) => {
          if (dragged === null) return;
          e.preventDefault();
          e.stopPropagation();
          const source = dragged;
          dragged = null;
          if (source === i) return;
          rows.splice(i, 0, rows.splice(source, 1)[0]);
          update();
        };
      }
      if ((gallery || blocks) && /^\/media\/\d+$/.test(fields.photo)) {
        const img = new Image();
        img.width = 120;
        img.loading = "lazy";
        img.src = fields.photo + "/thumb";
        card.append(img);
      }
      let preview;
      const group = blocks && ["@section", "@container"].includes(fields.type);
      const layout = group || (blocks && fields.type === "columns");
      if (group) {
        const settings = document.createElement("div");
        settings.className = "row";
        card.append(settings);
        function option(key, value) {
          if (value) fields[key] = value;
          else delete fields[key];
          set(JSON.stringify(rows));
        }
        for (const [key, label, values] of [
          [
            "padding",
            "@@spacing@@",
            { small: "@@small@@", medium: "@@medium@@", large: "@@large@@" },
          ],
          ["width", "@@width@@", { article: "@@article@@", wide: "@@wide@@" }],
          [
            "align",
            "@@alignment@@",
            { left: "@@left@@", center: "@@center@@", right: "@@right@@" },
          ],
        ]) {
          const select = document.createElement("select");
          select.setAttribute("aria-label", label);
          select.dataset.style = key;
          select.add(new Option(label + " · @@auto_2@@", ""));
          for (const [v, name] of Object.entries(values))
            select.add(new Option(name, v));
          select.value = fields[key] || "";
          select.onchange = () => option(key, select.value);
          settings.append(select);
        }
        const color = document.createElement("input");
        color.type = "color";
        color.value = fields.background || "#ffffff";
        color.setAttribute("aria-label", "@@background@@");
        color.oninput = () => option("background", color.value);
        settings.append("@@background@@", color);
        for (const [device, label] of [
          ["phone", "@@phone@@"],
          ["tablet", "@@tablet@@"],
          ["desktop", "@@desktop@@"],
        ]) {
          const wrap = document.createElement("label"),
            show = document.createElement("input");
          show.type = "checkbox";
          show.dataset.device = device;
          show.checked = fields[device] !== "hide";
          show.onchange = () => option(device, show.checked ? "" : "hide");
          wrap.append(show, label);
          settings.append(wrap);
        }
        button(settings, "@@no_background@@", () => {
          color.value = "#ffffff";
          option("background", "");
        });
      }
      if (layout) {
        title.textContent =
          (group
            ? fields.type === "@section"
              ? "@@section@@ "
              : "@@container_2@@ "
            : "@@columns@@ ") +
          (i + 1);
        if (depth < 2) {
          for (const k of group ? ["children"] : ["left", "right", "third"]) {
            if (!Object.hasOwn(fields, k)) continue;
            const section = document.createElement("details");
            const summary = document.createElement("summary");
            summary.textContent = {
              children: "@@content@@",
              left: "@@first_column@@",
              right: "@@second_column@@",
              third: "@@third_column@@",
            }[k];
            section.append(
              summary,
              repeatControl(
                tv,
                fields[k],
                (value) => {
                  fields[k] = value;
                  set(JSON.stringify(rows));
                },
                depth + 1,
              ),
            );
            card.append(section);
          }
        } else card.append("@@nesting_limit_reached@@.");
      }
      const shared = blocks && fields.type === "@shared";
      if (shared) {
        title.textContent = "@@linked_set@@ · " + fields.name;
        const entry = site.block_library?.[fields.name];
        if (entry?.field === field)
          button(card, "@@replace_with_copy@@", () => {
            rows.splice(i, 1, ...JSON.parse(entry.data));
            update();
          });
        else card.append("@@set_not_found@@");
      }
      const custom = layout || shared ? [] : sections.get(fields.type);
      if (blocks && !custom && fields.type !== "image") {
        preview = document.createElement(
          fields.type === "heading"
            ? "h2"
            : fields.type === "quote"
              ? "blockquote"
              : "p",
        );
        preview.style.whiteSpace = "pre-wrap";
        preview.textContent = fields.text || "";
        card.append(preview);
      }
      for (const [key, kind = "text"] of custom || columns) {
        if (
          blocks &&
          !custom &&
          !(fields.type === "image" ? ["photo", "alt"] : ["text"]).includes(key)
        )
          continue;
        const label = document.createElement("label");
        label.append(
          gallery || (blocks && !custom)
            ? {
                text: "@@text@@",
                photo: "@@image@@",
                alt: "@@alternative_text@@",
                caption: "@@caption@@",
              }[key]
            : key,
          tvControl({ fields }, key, { kind, options: [] }, () => {
            set(JSON.stringify(rows));
            if (preview) preview.textContent = fields.text || "";
            if (blocks && key === "photo") {
              if (fields.type === "image") {
                delete fields.widths;
                set(JSON.stringify(rows));
              }
              paint();
            }
            if (
              gallery &&
              key === "photo" &&
              card.querySelector("img") &&
              /^\/media\/\d+$/.test(fields.photo)
            )
              card.querySelector("img").src = fields.photo + "/thumb";
          }),
        );
        card.append(label);
      }
      if (blocks && fields.type === "image") {
        button(
          card,
          fields.widths ? "@@original_instead_of@@ WebP" : "@@responsive_variants@@ WebP",
          async () => {
            if (fields.widths) delete fields.widths;
            else {
              const file = (await action("media")).find(
                (f) => "/media/" + f.id === fields.photo,
              );
              if (!file?.webp?.length)
                throw Error("@@select_an_image_with@@ WebP");
              fields.widths = file.webp.join(",");
            }
            update();
          },
        ).className = "responsiveImage";
      }
      const actions = document.createElement("div");
      actions.className = "row";
      button(actions, "↑", () => {
        rows.splice(i - 1, 0, ...rows.splice(i, 1));
        update();
      }).disabled = i === 0;
      button(actions, "↓", () => {
        rows.splice(i + 1, 0, ...rows.splice(i, 1));
        update();
      }).disabled = i === rows.length - 1;
      button(actions, "@@copy@@", () => {
        rows.splice(i + 1, 0, structuredClone(fields));
        update();
      }).disabled = rows.length >= 100;
      button(actions, "@@remove@@", () => {
        if (confirm("@@remove_row@@ " + (i + 1) + "?")) {
          rows.splice(i, 1);
          update();
        }
      });
      if (field && role === "admin") {
        const pick = document.createElement("input"),
          wrap = document.createElement("label");
        pick.type = "checkbox";
        pick.className = "selectBlock";
        pick.onchange = () =>
          pick.checked ? selected.add(i) : selected.delete(i);
        wrap.append(pick, "@@add_to_set@@");
        actions.append(wrap);
        button(actions, "@@add_to_library@@", () => saveSet([fields])).className =
          "saveBlock";
      }
      card.append(actions);
      box.append(card);
    });
    if (gallery) {
      button(box, "@@add_images@@", async () => {
        workspacePanel("@@select_images@@");
        const selected = new Set();
        const files = await action("media");
        if (!files.length) {
          row("@@upload_images_to_the_media_library_first@@.");
          return;
        }
        button(list, "@@add_selected@@", () => {
          if (rows.length + selected.size > 100)
            throw Error("@@up_to_2@@ 100 @@images@@");
          for (const photo of selected)
            rows.push({ photo, caption: "", alt: "" });
          update();
          panel.close();
        });
        for (const file of files) {
          const url = "/media/" + file.id;
          const line = row(file.name),
            img = new Image(),
            check = document.createElement("input");
          check.type = "checkbox";
          check.setAttribute("aria-label", file.name);
          check.onchange = () =>
            check.checked ? selected.add(url) : selected.delete(url);
          img.src = url + "/thumb";
          img.loading = "lazy";
          img.onclick = () => check.click();
          line.prepend(check, img);
        }
      }).disabled = rows.length >= 100;
      return;
    }
    if (blocks) {
      if (field && depth === 0) {
        const preview = document.createElement("iframe");
        preview.title = "@@blocks_in_layout@@";
        preview.setAttribute("sandbox", "");
        preview.hidden = true;
        preview.style.cssText = "height:380px;width:100%;background:white";
        const refresh = button(box, "@@blocks_in_layout@@", async () => {
          refresh.disabled = true;
          try {
            const html = await api("preview", { site, id: key });
            if (!refresh.isConnected) return;
            preview.srcdoc = html;
            if (!preview.isConnected) refresh.after(preview);
            preview.hidden = false;
            refresh.textContent = "@@refresh_layout@@";
          } finally {
            refresh.disabled = false;
          }
        });
        refresh.className = "previewBlocks";
      }
      if (field) {
        if (role === "admin" && rows.length) {
          button(box, "@@save_set@@", () => saveSet(rows));
          button(box, "@@save_selected@@", () => {
            if (!selected.size) throw Error("@@check_blocks_to_add_to_the_library@@");
            saveSet(rows.filter((_, i) => selected.has(i)));
          }).className = "saveSelected";
        }
        button(box, "@@section_library@@", () => {
          workspacePanel("@@sections@@ · " + field);
          const sets = Object.entries(site.block_library || {}).filter(
            ([, v]) => v.field === field,
          );
          if (!sets.length) row("@@no_saved_sets_for_this_field@@");
          for (const [name, v] of sets) {
            const data = JSON.parse(v.data),
              line = row(name + " · " + data.length);
            if (depth === 0)
              button(line, "@@link@@", () => {
                if (rows.length >= 100) throw Error("@@up_to_2@@ 100 @@blocks@@");
                rows.push({ type: "@shared", name });
                panel.close();
                update();
              }).className = "linkBlock";
            button(line, "@@insert_copy@@", () => {
              if (rows.length + data.length > 100) throw Error("@@up_to_2@@ 100 @@blocks@@");
              rows.push(...data);
              panel.close();
              update();
            }).className = "insertBlock";
            if (role === "admin")
              button(line, "@@delete@@", () => {
                if (confirm("@@delete_set@@? @@inserted_copies_will_remain@@.")) {
                  delete site.block_library[name];
                  line.remove();
                  changed();
                }
              });
          }
        }).className = "openBlocks";
      }
      for (const [type, label] of Object.entries(types)) {
        button(box, "+ " + label, () => {
          rows.push(
            sections.has(type)
              ? { type }
              : type === "image"
                ? { type, photo: "", alt: "" }
                : { type, text: "" },
          );
          update();
        }).dataset.block = type;
      }
      if (depth < 2)
        for (const [type, label] of [
          ["@section", "@@section@@"],
          ["@container", "@@container_2@@"],
        ]) {
          button(box, "+ " + label, () => {
            rows.push({ type, children: "[]" });
            update();
          }).dataset.block = type;
        }
      if (depth < 2)
        for (const n of [2, 3]) {
          button(box, "+ " + n + " @@columns_2@@", () => {
            rows.push({
              type: "columns",
              left: "[]",
              right: "[]",
              ...(n === 3 ? { third: "[]" } : {}),
            });
            update();
          }).dataset.block = "columns" + n;
        }
      if (rows.length >= 100)
        box
          .querySelectorAll("[data-block]")
          .forEach((b) => (b.disabled = true));
      return;
    }
    button(box, "@@add_row@@", () => {
      rows.push({});
      update();
    }).disabled = rows.length >= 100;
  }
  paint();
  return box;
}
