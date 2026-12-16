async function library(action, data = {}) {
  return JSON.parse(await api("media", { action, ...data }));
}
function mediaMatch(file, text, path, tag, kind) {
  const terms = text.trim().toLowerCase().split(/\s+/);
  const all = [
    file.name,
    file.folder,
    file.alt,
    file.caption,
    file.credit,
    "#" + file.id,
    ...file.tags,
  ]
    .join(" ")
    .toLowerCase();
  return (
    terms.every((t) => all.includes(t)) &&
    (path === "/" ||
      file.folder === path ||
      (path && file.folder.startsWith(path + "/"))) &&
    (!tag || file.tags.includes(tag)) &&
    (!kind || file.mime === kind)
  );
}
function mediaFilters(files, folders, selection) {
  const bar = row("@@on_this_page@@"),
    input = document.createElement("input"),
    count = document.createElement("output");
  input.type = "search";
  input.placeholder = "@@title_3@@, #ID, alt @@or_tag@@";
  input.id = "mediaQuery";
  bar.append(input);
  function filter(label, values) {
    const s = document.createElement("select");
    s.setAttribute("aria-label", label);
    s.add(new Option(label, ""));
    for (const v of values) s.add(new Option(v, v));
    bar.append(s);
    return s;
  }
  const source = filter("@@root@@", folders);
  source.add(new Option("@@all_folders@@", "/"), 0);
  source.value = "/";
  const tag = filter(
    "@@all_tags@@",
    Array.from(new Set(files.flatMap((f) => f.tags))).sort(),
  );
  const kind = filter(
    "@@all_formats@@",
    Array.from(new Set(files.map((f) => f.mime))),
  );
  bar.append(count);
  const rows = [];
  bar.oninput = () => {
    let n = 0;
    for (const [file, r] of rows) {
      r.hidden = !mediaMatch(
        file,
        input.value,
        source.value,
        tag.value,
        kind.value,
      );
      if (!r.hidden) n++;
      else if (selection.delete(file))
        r.querySelector("input[type=checkbox]").checked = false;
    }
    count.textContent = n + " / " + files.length;
  };
  count.textContent = files.length + " / " + files.length;
  return rows;
}
async function copyEditor(file, reload) {
  const image = new Image();
  image.src = "/media/" + file.id;
  await image.decode();
  const W = image.naturalWidth,
    H = image.naturalHeight;
  list.replaceChildren();
  const header = row(
    "@@draw_a_rectangle_or_enter_pixel_coordinate@@. @@a_new_static_file_will_be_saved@@, @@original_is_unchanged@@.",
  );
  button(header, "@@back@@", reload);
  const frame = document.createElement("div"),
    outline = document.createElement("div"),
    canvas = document.createElement("canvas"),
    summary = document.createElement("output");
  frame.style =
    "position:relative;width:fit-content;max-width:100%;touch-action:none;cursor:crosshair";
  image.style =
    "width:auto;height:auto;max-width:100%;max-height:40vh;display:block";
  image.draggable = false;
  outline.style =
    "position:absolute;border:2px solid white;outline:1px solid black;pointer-events:none;box-shadow:inset 0 0 0 1px black";
  canvas.style =
    "display:block;max-width:100%;max-height:35vh;margin:12px auto";
  canvas.id = "copyPreview";
  frame.append(image, outline);
  list.append(frame);
  const controls = row("@@crop@@");
  function number(id, label, initial, max) {
    const input = document.createElement("input"),
      wrap = document.createElement("label");
    input.type = "number";
    input.min = 0;
    input.max = max;
    input.id = "copy" + id;
    input.value = initial;
    input.oninput = draw;
    wrap.append(label, input);
    controls.append(wrap);
    return input;
  }
  const left = number("X", "X", 0, W - 1),
    top = number("Y", "Y", 0, H - 1),
    width = number("W", "@@width@@", W, W),
    height = number("H", "@@height@@", H, H);
  const limit = number("Limit", "@@longest_side@@, @@to_2@@", Math.max(W, H), 8192),
    quality = number("Quality", "@@quality@@ JPEG", 85, 100),
    format = document.createElement("select");
  limit.min = quality.min = 1;
  quality.disabled = true;
  format.id = "copyFormat";
  format.add(new Option("PNG", "png"));
  format.add(new Option("JPEG · @@white_background@@", "jpeg"));
  format.onchange = () => {
    quality.disabled = format.value === "png";
    draw();
  };
  controls.append(format);
  const save = button(header, "@@save_copy@@", async () => {
    if (!draw()) return;
    const encoded = canvas
      .toDataURL("image/" + format.value, quality.valueAsNumber / 100)
      .split(",")[1];
    if (!encoded || encoded.length > 1333336)
      throw Error("@@reduce_crop_size@@: @@maximum@@ 1 @@mb@@");
    save.disabled = true;
    try {
      await action("upload", {
        name: "copy-" + file.id + "." + format.value,
        data: encoded,
      });
      await reload();
    } finally {
      save.disabled = false;
    }
  });
  save.id = "saveCopy";
  let turns = 0,
    flipX = 1,
    flipY = 1;
  button(controls, "↻ 90°", () => {
    turns = (turns + 1) % 4;
    draw();
  }).id = "rotateCopy";
  button(controls, "@@flip_horizontally@@", () => {
    flipX *= -1;
    draw();
  }).id = "flipX";
  button(controls, "@@flip_vertically@@", () => {
    flipY *= -1;
    draw();
  }).id = "flipY";
  button(controls, "@@reset_rotation_and_flips@@", () => {
    turns = 0;
    flipX = flipY = 1;
    draw();
  }).id = "resetTransform";
  list.append(summary, canvas);
  function draw() {
    const [x, y, w, h] = [left, top, width, height].map(
      (el) => el.valueAsNumber,
    );
    const valid =
      [x, y, w, h].every(Number.isInteger) &&
      x >= 0 &&
      y >= 0 &&
      w > 0 &&
      h > 0 &&
      x + w <= W &&
      y + h <= H;
    const scale = Math.min(1, limit.valueAsNumber / Math.max(w, h)),
      outW = Math.max(1, Math.round(w * scale)),
      outH = Math.max(1, Math.round(h * scale));
    save.disabled = canvas.hidden =
      !valid ||
      outW * outH > 4000000 ||
      !limit.value ||
      !limit.checkValidity() ||
      (!quality.disabled && (!quality.value || !quality.checkValidity()));
    outline.hidden = !valid;
    if (valid)
      Object.assign(outline.style, {
        left: (x / W) * 100 + "%",
        top: (y / H) * 100 + "%",
        width: (w / W) * 100 + "%",
        height: (h / H) * 100 + "%",
      });
    if (save.disabled) {
      summary.textContent = "@@check_bounds_and_size@@ (@@to_2@@ 4 @@mp@@)";
      return false;
    }
    canvas.width = turns % 2 ? outH : outW;
    canvas.height = turns % 2 ? outW : outH;
    summary.textContent =
      canvas.width + " × " + canvas.height + " · " + turns * 90 + "°";
    const ctx = canvas.getContext("2d");
    if (format.value === "jpeg") {
      ctx.fillStyle = "white";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
    }
    ctx.translate(canvas.width / 2, canvas.height / 2);
    ctx.scale(flipX, flipY);
    ctx.rotate((turns * Math.PI) / 2);
    ctx.drawImage(image, x, y, w, h, -outW / 2, -outH / 2, outW, outH);
    return true;
  }
  function point(e) {
    const b = image.getBoundingClientRect();
    return [
      Math.max(
        0,
        Math.min(W, Math.round(((e.clientX - b.left) * W) / b.width)),
      ),
      Math.max(
        0,
        Math.min(H, Math.round(((e.clientY - b.top) * H) / b.height)),
      ),
    ];
  }
  let origin;
  frame.onpointerdown = (e) => {
    origin = point(e);
    frame.setPointerCapture(e.pointerId);
  };
  frame.onpointermove = (e) => {
    if (!frame.hasPointerCapture(e.pointerId) || !origin) return;
    const [x, y] = point(e);
    left.value = Math.min(x, origin[0]);
    top.value = Math.min(y, origin[1]);
    width.value = Math.abs(x - origin[0]);
    height.value = Math.abs(y - origin[1]);
    draw();
  };
  draw();
}
function replaceMedia(file, reload) {
  list.replaceChildren();
  button(list, "@@back@@", reload);
  const old = new Image();
  old.src = "/media/" + file.id;
  old.alt = file.name;
  list.append(old);
  const review = document.createElement("section");
  selectFile(
    "@@replace@@ " + file.name + " · @@same_format@@",
    async (source) => {
      review.replaceChildren();
      if (source.size > 1000000) throw Error("@@up_to_2@@ 1 @@mb@@");
      const data = await new Promise((ok, fail) => {
        const reader = new FileReader();
        reader.onload = () => ok(reader.result.split(",")[1]);
        reader.onerror = () => fail(reader.error);
        reader.readAsDataURL(source);
      });
      const request = { id: file.id, data },
        plan = await library("replace", request);
      const preview = new Image();
      preview.src = "data:" + file.mime + ";base64," + data;
      preview.alt = source.name;
      preview.style = "width:auto;height:auto;max-height:40vh;max-width:100%";
      review.replaceChildren(
        preview,
        document.createTextNode(
          source.name +
            " · " +
            plan.width +
            " × " +
            plan.height +
            " · " +
            plan.bytes +
            " @@b@@",
        ),
      );
      button(review, "@@confirm_replacement@@", async () => {
        if (
          !confirm(
            "@@image_will_change_everywhere@@. @@previous_version_will_not_be_kept@@. @@continue@@?",
          )
        )
          return;
        await library("replace", { ...request, approval: plan.approval });
        await reload();
      }).id = "confirmReplacement";
    },
    file.mime,
  );
  list.append(review);
}
function imageUsage(file, reload) {
  const { graph } = inventory(site, []);
  const { depth } = impact(graph, "media:" + file.id, true);
  list.replaceChildren();
  button(list, "@@back@@", reload);
  row(
    file.name +
      " · @@found_2@@: " +
      depth.size +
      ". @@workspace@@: @@direct_links_and_possible_dependencies@@. @@external_sites_and_dynamic_links_excluded@@.",
  );
  const pages = new Map(site.pages.map((p) => ["pages:" + p.id, p]));
  const filter = document.createElement("input"),
    results = document.createElement("div");
  filter.placeholder = "@@search@@ · @@first@@ 200";
  list.append(filter, results);
  filter.oninput = () => {
    results.replaceChildren();
    for (const [ref, d] of depth) {
      const page = pages.get(ref),
        label =
          (d === 1 ? "@@direct_link@@" : "@@dependency@@ " + d) +
          " · " +
          ref +
          " " +
          (page?.title || "");
      if (!label.toLowerCase().includes(filter.value.toLowerCase())) continue;
      if (page && !page.deleted)
        button(results, label, () => {
          panel.close();
          tab = "pages";
          key = page.id;
          draw();
        });
      else {
        const line = document.createElement("p");
        line.textContent = label;
        results.append(line);
      }
      if (results.childElementCount === 200) break;
    }
  };
  filter.oninput();
}
async function mediaPanel(reload, cursors = [], q = "") {
  const folders = await library("folders");
  const locationBar = row("@@media_folders@@"),
    folder = document.createElement("select");
  folder.id = "libraryFolder";
  folder.add(new Option("@@root@@", ""));
  for (const path of folders) folder.add(new Option(path, path));
  locationBar.append(folder);
  if (role === "admin") {
    button(locationBar, "@@new_folder@@", async () => {
      const name = prompt("@@subfolder_name@@");
      if (!name) return;
      await library("create", {
        path: [folder.value, name].filter(Boolean).join("/"),
      });
      await reload();
    }).id = "newMediaFolder";
    button(locationBar, "@@delete_empty_folder@@", async () => {
      if (!folder.value || !confirm("@@delete@@ " + folder.value + "?")) return;
      await library("remove", { path: folder.value });
      await reload();
    });
  }
  if (role === "admin") {
    const presets = (site.crop_presets ??= {});
    const editor = row(
      "@@save_the_site@@. @@presets_for_images_with_a_focal_point_will@@.",
    );
    editor.insertAdjacentHTML(
      "beforeend",
      '<input id="presetName" placeholder="@@key_2@@: banner"><input id="presetW" type="number" value="800" aria-label="@@width@@"><input id="presetH" type="number" value="400" aria-label="@@height@@">',
    );
    button(editor, "@@apply_size@@", () => {
      const name = $("#presetName").value;
      if (
        !/^[a-z0-9-]{1,32}$/.test(name) ||
        ["square", "wide"].includes(name) ||
        name in Object.prototype
      )
        throw Error("@@check_key@@");
      presets[name] = [+$("#presetW").value, +$("#presetH").value];
      changed();
      reload();
    });
    for (const [name, size] of Object.entries(presets)) {
      button(row(name + " · " + size.join("×")), "@@delete_preset@@", () => {
        delete presets[name];
        changed();
        reload();
      });
    }
  }
  if (role !== "viewer") {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = "image/png,image/jpeg,image/gif,image/webp";
    input.multiple = true;
    const zone = row(
      "@@choose_or_drop@@ PNG, JPG, GIF, WebP · @@to_2@@ 1 @@mb_each@@",
    );
    zone.append(input);
    const upload = guarded(async (files) => {
      if (input.disabled || !files.length) return;
      if (files.length > 100) throw Error("@@up_to_2@@ 100 @@files_queued@@");
      input.disabled = true;
      const queue = Array.from(files),
        progress = document.createElement("progress"),
        status = document.createElement("output"),
        report = document.createElement("ol");
      progress.id = "uploadProgress";
      progress.max = queue.length;
      progress.value = 0;
      status.setAttribute("aria-live", "polite");
      zone.append(progress, status, report);
      let stop = false;
      button(zone, "@@stop_after_file@@", () => {
        stop = true;
      }).id = "stopUpload";
      const items = queue.map((file) => {
        const el = document.createElement("li");
        el.textContent = file.name + " · @@waiting@@";
        report.append(el);
        return el;
      });
      for (const [i, file] of queue.entries()) {
        if (stop || !zone.isConnected || !panel.open) break;
        items[i].textContent = file.name + " · @@uploading@@";
        status.textContent = i + 1 + " / " + queue.length;
        try {
          if (file.size > 1000000) throw Error("@@maximum_2@@ 1 @@mb@@");
          const data = await new Promise((ok, fail) => {
            const reader = new FileReader();
            reader.onload = () => ok(reader.result.split(",")[1]);
            reader.onerror = () => fail(reader.error);
            reader.readAsDataURL(file);
          });
          await action("upload", { name: file.name, data });
        } catch (e) {
          items[i].textContent = file.name + " · @@error_2@@: " + e.message;
          progress.value++;
          continue;
        }
        items[i].textContent = file.name + " · @@done_2@@";
        progress.value++;
      }
      if (zone.isConnected && panel.open) {
        await reload();
        if ($("#mediaQuery")) {
          const result = document.createElement("details"),
            title = document.createElement("summary");
          title.textContent =
            "@@processed@@: " + progress.value + " / " + queue.length;
          result.id = "uploadReport";
          result.append(title, report);
          list.prepend(result);
        }
      }
    });
    input.onchange = () => upload(input.files);
    zone.ondragover = (e) => e.preventDefault();
    zone.ondrop = (e) => {
      e.preventDefault();
      upload(e.dataTransfer.files);
    };
  }
  const selection = new Set();
  if (role === "admin") {
    const bar = row("@@group@@ · @@to_2@@ 50 @@images@@");
    button(bar, "@@duplicates_2@@", async () => {
      let result;
      do {
        result = await library("duplicates");
        if (!bar.isConnected || !panel.open) return;
      } while (result.more);
      list.replaceChildren();
      button(list, "@@back@@", reload);
      const names = new Map(files.map((f) => [f.id, f.name]));
      if (!result.groups.length) row("@@no_identical_files@@");
      for (const ids of result.groups) {
        const line = row("@@identical_content@@ · " + ids.length);
        for (const id of ids) {
          const link = document.createElement("a");
          link.textContent = "#" + id + " " + (names.get(id) || "");
          link.href = "/media/" + id;
          link.target = "_blank";
          link.rel = "noopener";
          line.append(link);
        }
      }
    }).id = "mediaDuplicates";
    const batch = () => {
      if (!selection.size || selection.size > 50)
        throw Error("@@select_from_2@@ 1 @@to_2@@ 50 @@images@@");
      return [...selection];
    };
    button(bar, "@@move_to_selected_folder@@", async () => {
      await library("move", {
        folder: folder.value,
        ids: batch().map((f) => f.id),
      });
      await reload();
    }).id = "moveMedia";
    button(bar, "@@tags_and_categories@@", async () => {
      const files = batch(),
        text = prompt(
          "@@replace_tags_separated_by_commas@@. @@categories@@: @@color_2@@:@@red@@. @@an_empty_string_removes_all_tags@@.",
          files.length === 1 ? files[0].tags.join(", ") : "",
        );
      if (text === null) return;
      await library("tags", {
        ids: files.map((f) => f.id),
        tags: text
          .split(",")
          .map((t) => t.trim())
          .filter(Boolean),
      });
      await reload();
    }).id = "mediaTags";
    button(bar, "@@metadata@@", () => {
      const files = batch(),
        args = { ids: files.map((f) => f.id) };
      list.replaceChildren();
      row(
        "@@change_checked_fields_for@@ " +
          files.length +
          " @@images@@. @@leave_blank_to_clear_a_field@@.",
      );
      const fields = [];
      for (const [key, title] of [
        ["alt", "@@alternative_text@@"],
        ["caption", "@@caption@@"],
        ["credit", "@@author@@ / @@source_2@@"],
      ]) {
        const r = row(title),
          check = document.createElement("input"),
          value = document.createElement("input");
        check.type = "checkbox";
        check.setAttribute("aria-label", "@@edit_2@@ " + title);
        value.setAttribute("aria-label", title);
        if (files.length === 1) value.value = files[0][key];
        value.oninput = () => (check.checked = true);
        r.prepend(check);
        r.append(value);
        fields.push({ key, check, value });
      }
      button(list, "@@apply@@", async () => {
        const patch = { ...args };
        for (const { key, check, value } of fields)
          if (check.checked) patch[key] = value.value;
        if (Object.keys(patch).length === 1) throw Error("@@select_fields@@");
        await library("metadata", patch);
        await reload();
      }).id = "applyMetadata";
      button(list, "@@back@@", reload);
    }).id = "editMetadata";
    button(bar, "@@description_2@@ alt", async () => {
      const files = batch(),
        alt = prompt(
          "@@new_shared@@ alt @@for_future_inserts@@ (" + files.length + ")",
        );
      if (alt === null) return;
      if (!(await action("describe", { ids: files.map((f) => f.id), alt })))
        throw Error("@@media_library_changed@@");
      await reload();
    });
    button(bar, "@@refresh_crops@@", async () => {
      const files = batch(),
        errors = [];
      if (
        !confirm(
          "@@regenerate_variants_using_saved_focus_or_c@@ " +
            files.length +
            " @@files_2@@? @@each_file_is_saved_separately@@.",
        )
      )
        return;
      panel.inert = true;
      try {
        for (const f of files) {
          try {
            await action("crop", {
              id: f.id,
              x: f.x < 0 ? 50 : f.x,
              y: f.y < 0 ? 50 : f.y,
            });
          } catch {
            errors.push(f.name);
          }
        }
      } finally {
        panel.inert = false;
      }
      await reload();
      if (errors.length) throw Error("@@not_processed@@: " + errors.join(", "));
    });
  }
  const page = await action("media_page", {
    limit: 50,
    before: cursors.at(-1),
    q,
  });
  const pager = row("@@page@@ " + (cursors.length + 1));
  const search = document.createElement("input");
  search.placeholder = "@@entire_library@@: @@name_2@@, @@tag@@, @@folder@@, MIME";
  search.value = q;
  pager.append(search);
  async function go(stack, term) {
    list.replaceChildren();
    await mediaPanel(reload, stack, term);
  }
  button(pager, "@@search_all@@", () => go([], search.value.trim()));
  if (cursors.length) button(pager, "@@back@@", () => go(cursors.slice(0, -1), q));
  if (page.more)
    button(pager, "@@next@@", () => go([...cursors, page.items.at(-1).id], q));
  const files = page.items,
    rows = mediaFilters(files, folders, selection);
  for (const file of files) {
    const r = row(
      (file.folder ? file.folder + "/" : "") +
        file.name +
        " · " +
        Math.ceil(file.size / 1024) +
        " @@kb@@" +
        (file.alt ? " · " + file.alt : "") +
        [file.caption, file.credit]
          .filter(Boolean)
          .map((s) => " · " + s)
          .join("") +
        file.tags.map((t) => " #" + t).join(""),
    );
    rows.push([file, r]);
    r.dataset.imageId = file.id;
    if (role === "admin") {
      const pick = document.createElement("input");
      pick.type = "checkbox";
      pick.setAttribute("aria-label", "@@select@@ " + file.name);
      pick.onchange = () =>
        pick.checked ? selection.add(file) : selection.delete(file);
      r.prepend(pick);
    }
    const img = new Image(),
      url = "/media/" + file.id;
    img.src = url + "/thumb";
    img.loading = "lazy";
    r.prepend(img);
    if (role === "admin")
      button(r, "@@crop_a_copy@@", () =>
        copyEditor(file, reload),
      ).dataset.copyImage = file.id;
    if (role === "admin")
      button(r, "@@used_by@@", () =>
        imageUsage(file, reload),
      ).dataset.usage = file.id;
    if (role === "admin")
      button(r, "@@replace_file@@", () =>
        replaceMedia(file, reload),
      ).dataset.replaceImage = file.id;
    if (role === "admin")
      button(r, "@@file_versions@@", async () => {
        const items = await library("history", { id: file.id });
        if (!items.length) return alert("@@no_earlier_versions_2@@");
        list.replaceChildren();
        button(list, "@@back@@", reload);
        for (const item of items)
          button(
            list,
            "@@restore@@ №" +
              item.revision +
              " · " +
              new Date(item.created * 1000).toLocaleString() +
              " · " +
              item.actor,
            async () => {
              const request = { id: file.id, revision: item.revision };
              const plan = await library("restore", request);
              if (
                !confirm(
                  "@@change_file_across_all_publications@@? " +
                    plan.width +
                    "×" +
                    plan.height +
                    " · " +
                    plan.bytes +
                    " @@b@@\n" +
                    plan.before +
                    " → " +
                    plan.after,
                )
              )
                return;
              await library("restore", { ...request, approval: plan.approval });
              await reload();
            },
          );
      });
    button(r, "@@address_2@@", () => prompt("@@file_path@@", url));
    button(r, "@@optimized_address@@", () =>
      prompt("WebP, @@if_smaller@@, @@otherwise_original@@", url + "/optimized"),
    );
    if (file.webp?.length)
      button(r, "@@responsive@@ HTML", () => {
        const srcset = file.webp
          .map((w) => url + "/webp/" + w + " " + w + "w")
          .join(", ");
        prompt(
          "@@code_for_template_or_chunk@@. @@fill_in@@ alt @@and_refine@@ sizes.",
          '<picture><source type="image/webp" srcset="' +
            srcset +
            '" sizes="100vw"><img loading="lazy" src="' +
            url +
            '" alt=""></picture>',
        );
      });
    if (file.x >= 0)
      for (const [kind, title] of [
        ["wide", "@@wide_2@@"],
        ["square", "@@square@@"],
        ...Object.keys(baseline.crop_presets || {}).map((name) => [name, name]),
      ]) {
        const preview = new Image();
        preview.src = url + "/crop/" + kind;
        preview.loading = "lazy";
        r.append(preview);
        button(r, title, () => prompt(title, preview.getAttribute("src")));
      }
    if (role === "admin")
      button(r, "@@crop_2@@", () => {
        list.replaceChildren();
        const header = row(
          "@@click_the_main_subject@@. @@square_up_to@@ 256×256 @@and_wide_crop_up_to@@ 960×540 @@will_replace_previous_variants@@. @@original_will_be_kept@@.",
        );
        const photo = new Image();
        photo.src = url;
        photo.id = "focusImage";
        photo.style =
          "max-width:100%;max-height:45vh;cursor:crosshair;display:block";
        const point = document.createElement("p");
        list.append(photo, point);
        let x = file.x < 0 ? 50 : file.x,
          y = file.y < 0 ? 50 : file.y;
        function show() {
          point.textContent = "@@focus@@: " + x + "% @@from_left@@, " + y + "% @@from_top@@";
        }
        show();
        photo.onclick = (e) => {
          const box = photo.getBoundingClientRect();
          x = Math.round(((e.clientX - box.left) * 100) / box.width);
          y = Math.round(((e.clientY - box.top) * 100) / box.height);
          show();
        };
        button(header, "@@save_variants@@", async () => {
          await action("crop", { id: file.id, x, y });
          await reload();
        }).id = "saveCrop";
        button(header, "@@cancel@@", reload);
      });
    if (
      tab === "pages" &&
      role !== "viewer" &&
      (!$("#resourceKind") || $("#resourceKind").value === "document")
    )
      button(r, "@@insert@@", () => {
        const p = site.pages.find((x) => x.id === key);
        const insert = new Image();
        insert.setAttribute("src", url);
        insert.alt = file.alt || "";
        p.content += "\n\n" + insert.outerHTML.replaceAll("[", "&#91;") + "\n";
        openPage(key);
      });
    if (role === "admin")
      button(r, "@@delete@@", async () => {
        if (confirm("@@delete_file_immediately@@? @@history_does_not_restore_files@@.")) {
          await action("delete", { id: file.id });
          await reload();
        }
      });
  }
}
