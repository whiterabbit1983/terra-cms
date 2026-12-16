const panel = $("#panel"),
  list = $("#list");
async function action(action, args = {}) {
  return JSON.parse(await api("action", { action, ...args }));
}
function permissions() {
  const admin = role === "admin",
    viewer =
      !admin &&
      role !== "editor" &&
      !site.policies?.[role]?.grants.includes("edit");
  for (const b of document.querySelectorAll("nav button"))
    b.hidden = !admin && b.dataset.tab !== "pages";
  for (const b of document.querySelectorAll("[data-tool]")) {
    b.hidden =
      b.dataset.tool === "notices"
        ? false
        : b.dataset.tool === "dashboard"
          ? !admin && !Object.hasOwn(site.dashboards || {}, role)
          : b.dataset.tool === "files"
            ? !Object.keys(fileSources).length
            : b.dataset.tool === "password"
              ? __OWNER__
              : ["drafts", "calendar"].includes(b.dataset.tool)
                ? viewer
                : !admin &&
                  !["media", "trash", "sources"].includes(b.dataset.tool);
    b.onclick = guarded(() => openTool(b.dataset.tool, b.textContent));
  }
  const quick = $("#quickTools");
  quick.replaceChildren();
  for (const name of Object.hasOwn(site.workspaces || {}, role)
    ? site.workspaces[role]
    : []) {
    const original = document.querySelector(
      '#tools [data-tool="' + name + '"]',
    );
    if (original && !original.hidden)
      button(quick, original.textContent, () => original.click());
  }
  quick.hidden = !quick.children.length;
  $("#editor").inert = viewer;
  $("#add").hidden = $("#save").hidden = viewer;
}
function guarded(fn) {
  return async (...args) => {
    try {
      await fn(...args);
    } catch (e) {
      alert(e.message);
    }
  };
}
function button(parent, label, fn) {
  const b = document.createElement("button");
  b.textContent = label;
  b.onclick = guarded(fn);
  parent.append(b);
  return b;
}
function row(name) {
  const div = document.createElement("div");
  div.className = "row";
  const label = document.createElement("span");
  label.className = "spacer";
  label.textContent = name;
  div.append(label);
  list.append(div);
  return div;
}
function openPage(id) {
  panel.close();
  tab = "pages";
  key = id;
  $("#filter").value = "";
  changed();
  draw();
}
async function openTool(tool, title) {
  if (tool === "clear") {
    await action("clear");
    statusText("@@cache_cleared@@");
    return;
  }
  list.replaceChildren();
  $("#panel h2").textContent = title;
  if (!panel.open) panel.showModal();
  const reload = () => openTool(tool, title);
  if (tool === "downloads") return downloadTools(reload);
  if (tool === "password") return passwordTools();
  if (tool === "sessions") return sessionTools(reload);
  if (tool === "audit") return auditPanel();
  if (tool === "sources") return sourceTools();
  if (tool === "drafts") return draftTools(reload);
  if (tool === "calendar") return editorialCalendar();
  if (tool === "diagnostics") return diagnosticsTools(reload);
  if (tool === "jobs") return jobTools(reload);
  if (tool === "dashboard") return dashboard(reload);
  if (tool === "replace") return replacePanel();
  if (tool === "branches") return branchPanel();
  if (tool === "notices") return noticePanel();
  if (tool === "preflight") return preflightPanel();
  if (tool === "links") return linksPanel();
  if (tool === "impact") return impactPanel();
  if (tool === "unused") return unusedPanel();
  if (tool === "csv") return csvPanel();
  if (tool === "contexts") return siteContexts(reload);
  if (tool === "routes") return routeTools(reload);
  if (tool === "dictionary") return dictionaryTools();
  if (tool === "categories") return categoryTools(reload);
  if (tool === "sections") {
    const sections = await action("sections");
    if (!sections.length) row("@@no_enabled_extensions_with_sections@@.");
    for (const name of sections) {
      const line = row(name);
      button(line, "@@open@@", () => renderSection(name, reload));
      const link = document.createElement("a");
      link.textContent = "@@separate_page@@";
      link.href = "/admin?sections#" + name;
      link.target = "_blank";
      link.rel = "noopener";
      line.append(link);
    }
    return;
  }
  if (tool === "comments") return commentTools();
  if (tool === "inbox") return inboxTools();
  if (tool === "catalogFilter") {
    button(list,"@@query_builder@@",queryBuilder).id="queryBuilder";
    const header = row(
      "@@choose_up_to_four_lists_and_one_number@@. @@copy_the_tag_into_the_template@@.",
    );
    const parent = document.createElement("select"),
      chunk = document.createElement("select");
    for (const p of site.pages)
      if (!p.deleted && !p.restricted) parent.add(new Option(p.title, p.id));
    for (const key of Object.keys(site.chunks)) chunk.add(new Option(key, key));
    header.append(parent, chunk);
    const options = [];
    for (const [key, tv] of Object.entries(site.variables)) {
      if (!["select", "radio", "multiselect", "number"].includes(tv.kind))
        continue;
      const check = document.createElement("input");
      check.type = "checkbox";
      row(key + " · " + tv.kind).prepend(check);
      options.push({ key, check, kind: tv.kind });
    }
    const result = document.createElement("textarea");
    result.readOnly = true;
    button(row("@@query_tag@@"), "@@generate@@", () => {
      result.value = "";
      const fields = options.filter((o) => o.check.checked),
        numbers = fields.filter((o) => o.kind === "number").length;
      if (
        !fields.length ||
        numbers > 1 ||
        fields.length - numbers > 4 ||
        !chunk.value
      )
        throw Error("@@check_chunk_and_field_set@@");
      result.value =
        "[[Catalog? &parent=`" +
        parent.value +
        "` &tpl=`" +
        chunk.value +
        "` &filters=`" +
        fields.map((o) => o.key).join(",") +
        "` &paginate=`1`]]";
      result.select();
    });
    list.append(result);
    return;
  }
  if (tool === "models") {
    const models = (site.models ??= {});
    const line = row(
      "@@document_types@@ · @@required_fields_checked_at_publication@@",
    );
    line.insertAdjacentHTML(
      "beforeend",
      '<input id="modelKey" placeholder="@@key_2@@"><input id="modelLabel" placeholder="@@title_3@@"><select id="modelTemplate"></select><input id="modelFields" placeholder="@@keys@@ TV @@comma_separated@@"><input id="modelHandler" placeholder="@@handler_package@@ (@@optional@@)">',
    );
    for (const t of Object.keys(site.templates))
      $("#modelTemplate").add(new Option(t, t));
    button(line, "@@apply@@", () => {
      const k = $("#modelKey").value.trim();
      if (!/^[a-zA-Z0-9_-]+$/.test(k) || k in Object.prototype)
        throw Error("@@check_key@@");
      models[k] = {
        label: $("#modelLabel").value.trim(),
        handler: $("#modelHandler").value.trim(),
        template: $("#modelTemplate").value,
        required: $("#modelFields")
          .value.split(",")
          .map((v) => v.trim())
          .filter(Boolean),
      };
      changed();
      reload();
    }).id = "applyModel";
    for (const [k, m] of Object.entries(models)) {
      const item = row(
        k +
          " · " +
          m.label +
          " · " +
          m.template +
          " · " +
          m.required.join(", "),
      );
      button(item, "@@edit_2@@", () => {
        $("#modelKey").value = k;
        $("#modelLabel").value = m.label;
        $("#modelHandler").value = m.handler || "";
        $("#modelTemplate").value = m.template;
        $("#modelFields").value = m.required.join(",");
      });
      button(item, "@@delete@@", () => {
        if (site.pages.some((x) => x.model === k))
          throw Error("@@type_in_use@@");
        delete models[k];
        changed();
        reload();
      });
    }
    return;
  }
  if (tool === "preferences") return preferenceTools(reload);
  if (tool === "webforms") return webformTools(reload);
  if (tool === "transfer") return configTransfer();
  if (tool === "workspaces") return workspaceBuilder();
  if (tool === "forms") return formTools();
  if (tool === "visitors") return visitorTools(reload);
  if (["access", "packages", "files", "import"].includes(tool))
    return extraTool(tool, reload);
  if (tool === "variables") {
    site.variables ??= {};
    list.innerHTML =
      '<div class="row"><input id="tvName" placeholder="@@name@@ TV"><select id="tvKind"><option value="text">@@row@@</option><option value="number">@@number@@</option><option value="textarea">@@text@@</option><option value="select">@@list@@</option><option value="image">@@image@@</option><option value="resource">@@page@@</option><option value="checkbox">@@checkbox@@</option><option value="radio">@@radio_buttons@@</option><option value="multiselect">@@multiple_options@@</option><option value="color">@@color@@</option><option value="date">@@date@@</option><option value="time">@@time@@</option><option value="repeater">@@repeater@@</option><option value="gallery">@@gallery@@</option><option value="blocks">@@page_blocks@@</option></select><select id="tvTemplate"><option value="">@@all_templates@@</option></select><select id="tvBinding" aria-label="@@source_3@@ TV"><option value="">@@default@@</option><option value="inherit">@@inherit_from_parent_2@@</option><option value="title">@@page_title@@</option><option value="slug">@@page_alias@@</option><option value="setting">@@context_setting@@</option></select><select id="tvOutput" aria-label="@@output_format@@"></select><input hidden id="tvSetting" placeholder="@@setting_key@@"><input id="tvDefault" placeholder="@@default@@"><input id="tvOptions" placeholder="@@options_separated_by@@ |"></div>';
    row(
      "@@separate_options_and_multiple_values_with@@ |. @@checkbox@@: 1 @@or@@ 0. @@page@@: ID. @@date@@: @@yyyy@@-@@mm@@-@@dd@@. @@time@@: @@hh@@:@@mm@@. @@color@@: #RRGGBB.",
    );
    row(
      "@@repeater@@: @@define_columns_in_options@@, @@for_example@@ title|price:number|photo:image. @@in_template@@: [[Rows? &field=`cards` &tpl=`Card`]]. @@in_chunk@@: [[+idx]] · [[+title]].",
    );
    $("#tvKind").add(new Option("@@extension@@", "custom"));
    row(
      "@@for_extensions_separate_field_type_and_pac@@ |, @@for_example@@ text|Stamp. @@types@@: text, textarea, number, date.",
    );
    $("#tvKind").onchange = () => {
      const output = $("#tvOutput"),
        text = { upper: "@@uppercase@@", lower: "@@lowercase@@" };
      const options = {
        text,
        textarea: text,
        select: text,
        radio: text,
        date: { dmy: "@@dd@@.@@mm@@.@@yyyy@@", mdy: "@@mm@@/@@dd@@/@@yyyy@@" },
        image: { thumbnail: "@@thumbnail_url@@" },
        resource: { title: "@@page_title@@" },
        checkbox: { yesno: "@@yes@@ / @@no@@" },
        multiselect: { commas: "@@comma_separated_2@@" },
      };
      output.replaceChildren(new Option("@@standard_output@@", ""));
      for (const [k, v] of Object.entries(options[$("#tvKind").value] || {}))
        output.add(new Option(v, k));
    };
    $("#tvKind").onchange();
    $("#tvBinding").onchange = () => {
      $("#tvSetting").hidden = $("#tvBinding").value !== "setting";
    };
    for (const k of Object.keys(site.templates))
      $("#tvTemplate").add(new Option(k, k));
    button(list.firstChild, "@@apply@@", () => {
      const k = $("#tvName").value.trim();
      if (!/^[a-zA-Z0-9_-]+$/.test(k) || k in Object.prototype)
        throw Error("@@invalid_name@@");
      let binding = $("#tvBinding").value;
      if (
        ["title", "slug", "setting"].includes(binding) &&
        !["text", "textarea"].includes($("#tvKind").value)
      )
        throw Error("@@this_source_supports_string_or_text_fields@@");
      if (binding === "setting") {
        const name = $("#tvSetting").value.trim();
        if (!/^[a-zA-Z0-9_-]{1,96}$/.test(name))
          throw Error("@@check_setting_key@@");
        binding += ":" + name;
      }
      site.variables[k] = {
        template: $("#tvTemplate").value,
        kind: $("#tvKind").value,
        ...(binding ? { binding } : {}),
        ...($("#tvOutput").value ? { output: $("#tvOutput").value } : {}),
        fallback: $("#tvDefault").value,
        options:
          $("#tvKind").value === "gallery"
            ? []
            : $("#tvOptions")
                .value.split("|")
                .map((x) => x.trim())
                .filter(Boolean),
      };
      changed();
      draw();
      reload();
    });
    row(
      "@@page_blocks@@: @@specify_sections_separated_by@@ | @@in_options@@, @@for_example@@ Promo=title,body:textarea|Price=cost:number. @@create_matching_chunks_first@@.",
    );
    for (const [k, tv] of Object.entries(site.variables)) {
      const r = row(
        k + " · " + tv.kind + " · " + (tv.template || "@@all_templates@@"),
      );
      button(r, "@@edit_2@@", () => {
        $("#tvName").value = k;
        $("#tvKind").value = tv.kind;
        $("#tvKind").onchange();
        $("#tvOutput").value = tv.output || "";
        $("#tvTemplate").value = tv.template;
        const [binding, setting = ""] = (tv.binding || "").split(":");
        $("#tvBinding").value = binding;
        $("#tvSetting").value = setting;
        $("#tvBinding").onchange();
        $("#tvDefault").value = tv.fallback;
        $("#tvOptions").value = tv.options.join("|");
      });
      button(r, "@@remove@@", () => {
        delete site.variables[k];
        changed();
        draw();
        reload();
      });
    }
  } else if (tool === "trash") {
    for (const p of site.pages.filter((x) => x.deleted)) {
      const r = row(p.title + " · #" + p.id);
      if (role === "viewer") continue;
      button(r, "@@restore@@", () => {
        if (site.pages.some((x) => x.id === p.parent && x.deleted))
          throw Error("@@restore_parent_first@@");
        p.deleted = false;
        openPage(p.id);
      });
      if (role === "admin")
        button(r, "@@delete@@", () => {
          if (site.pages.some((x) => x.parent === p.id))
            throw Error("@@remove_child_pages_first@@");
          if (confirm("@@remove_from_trash@@?")) {
            site.pages = site.pages.filter((x) => x.id !== p.id);
            delete site.context_settings?.[p.id];
            delete site.object_denials?.[p.id];
            changed();
            reload();
          }
        });
    }
  } else if (tool === "history") {
    for (const rev of await action("history")) {
      const r = row(
        "№ " + rev.version + " · " + rev.author + " · " + rev.created + " UTC",
      );
      button(r, "@@load@@", async () => {
        if (
          !confirm(
            "@@replace_editor_content@@? @@to_apply_click@@ «@@save_all@@».",
          )
        )
          return;
        const old = await action("revision", { version: rev.version });
        old.version = site.version;
        old.groups ??= {};
        old.policies ??= {};
        site = old;
        openPage(1);
      });
    }
  } else if (tool === "users") {
    list.innerHTML =
      '<div class="row"><input placeholder="@@username@@" required><select><option value="editor">@@editors@@</option><option value="viewer">@@viewers@@</option><option value="admin">@@administrators@@</option></select></div>';
    for (const k of Object.keys(site.policies || {}))
      $("#list select").add(new Option(k, k));
    button(list.firstChild, "@@add@@", async () => {
      const result = await action("create", {
        name: $("#list input").value.trim(),
        role: $("#list select").value,
      });
      await reload();
      const field = document.createElement("input");
      field.readOnly = true;
      field.value = result.key;
      row("@@login_password@@ (@@shown_once@@)").append(field);
      field.select();
    });
    button(list,"@@editorial_activity@@",staffActivity).id="staffActivity";
    button(list,"@@staff_groups@@",staffDirectory).id="staffDirectory";
    for (const u of await action("users")) {
      const r = row(u.name + " · " + u.role);
      button(r,"@@profile@@",()=>staffProfile(u.name));
      resetButton(r, "manager", u.name);
      button(r, "@@revoke_access@@", async () => {
        if (confirm("@@delete_user@@?")) {
          await action("revoke", { name: u.name });
          await reload();
        }
      });
    }
  } else if (tool === "media") {
    await mediaPanel(reload);
  }
  if (!list.children.length) list.textContent = "@@empty_2@@";
}
