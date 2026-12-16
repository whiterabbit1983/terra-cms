// UTF-8 comma-separated interchange. Every free-text cell has a literal apostrophe prefix.
function csvExport(version, pages) {
  const cell = (s) => "\"'" + s.replaceAll('"', '""') + '"';
  if (!pages.length || pages.length > 256)
    throw Error("@@select_from@@ 1 @@to_2@@ 256 @@documents@@");
  const output =
    [
      "version,id,title,content",
      ...pages.map((p) =>
        [version, p.id, cell(p.title), cell(p.content)].join(","),
      ),
    ].join("\r\n") + "\r\n";
  if (new TextEncoder().encode(output).length > 4_000_000)
    throw Error("@@reduce_the_selection_to@@ 4 @@mb@@");
  return output;
}
function csvCell(text, i, error) {
  const read = () => {
    if (text[i++] !== '"' || text[i++] !== "'") error();
    const pieces = [];
    for (;;) {
      const n = text.indexOf('"', i);
      if (n < 0) error();
      pieces.push(text.slice(i, n));
      i = n + 1;
      if (text[i] !== '"') return pieces.join("");
      pieces.push('"');
      i++;
    }
  };

  const value = read();
  return { value, next: i };
}
function csvNew(text, site, destination) {
  const header = /^\uFEFF?key,parent,slug,template,title,content\r?\n/.exec(
    text,
  );
  if (
    !header ||
    !site.pages.some((p) => p.id === destination && !p.deleted && !p.restricted)
  )
    throw Error("@@check_header@@ CSV @@and_parent@@");
  const keys = new Map(),
    rows = [];
  let max = site.pages.reduce((v, p) => Math.max(v, p.id), 0),
    i = header[0].length;
  const error = () => {
    throw Error("@@invalid_record@@ CSV №" + (rows.length + 1));
  };
  const prefix = /([1-9]\d{0,9}),(0|[1-9]\d{0,9}),/y;
  while (i < text.length) {
    prefix.lastIndex = i;
    const match = prefix.exec(text);
    if (!match || keys.has(match[1]) || rows.length >= 256 || max >= 4294967295)
      error();
    i = prefix.lastIndex;
    const values = [];
    for (let j = 0; j < 4; j++) {
      if (j && text[i++] !== ",") error();
      const { value, next } = csvCell(text, i, error);
      values.push(value);
      i = next;
    }
    if (i < text.length) {
      if (text[i] === "\r") i++;
      if (text[i++] !== "\n") error();
    }
    const [slug, template, title, content] = values;
    if (!title.trim() || !slug || !Object.hasOwn(site.templates, template))
      error();
    keys.set(match[1], ++max);
    rows.push({
      id: max,
      parent: match[2],
      slug,
      template,
      title,
      content,
      fields: {},
      published: false,
      menu: false,
      audience: [],
    });
  }
  if (!rows.length) error();
  for (const p of rows) {
    p.parent = p.parent === "0" ? destination : keys.get(p.parent);
    if (!p.parent) throw Error("@@parent_not_found_for@@ " + p.slug);
  }
  return rows;
}
function importTree(pages, destination) {
  const children = new Map(),
    output = [];
  for (const p of pages) {
    if (!children.has(p.parent)) children.set(p.parent, []);
    children.get(p.parent).push(p);
  }
  const seen = new Set();
  function visit(id, depth) {
    for (const p of children.get(id) || []) {
      if (depth > 32 || seen.has(p.id))
        throw Error("@@cycle_or_excessive_depth@@");
      seen.add(p.id);
      output.push({ p, depth });
      visit(p.id, depth + 1);
    }
  }
  visit(destination, 0);
  if (!output.length || output.length !== pages.length)
    throw Error("@@branch_contains_inaccessible_nodes_or_a_cy@@");
  return output;
}
function renderImportTree(pages, destination, report) {
  const entries = importTree(pages, destination);
  const paths = new Map(report.routes.map(([id, path]) => [id, path]));
  row(
    "@@container@@ #" +
      destination +
      " · @@new_documents@@: " +
      entries.length +
      ". @@checks_passed@@. @@nothing_saved_yet@@.",
  );
  const tree = document.createElement("section");
  tree.id = "proposedTree";
  list.append(tree);
  for (const { p, depth } of entries) {
    const details = document.createElement("details"),
      item = document.createElement("summary"),
      body = document.createElement("pre");
    details.style.marginInlineStart = depth * 16 + "px";
    item.textContent =
      "#" +
      p.id +
      " · " +
      p.title +
      " · " +
      paths.get(p.id) +
      " · " +
      p.template;
    body.textContent = p.content;
    details.append(item, body);
    tree.append(details);
  }
  return entries[0].p.id;
}
function csvChanges(text, site) {
  const error = () => {
    throw Error("@@check_format@@ CSV, @@site_version_and_uniqueness_of@@ ID");
  };
  const header = /^\uFEFF?version,id,title,content\r?\n/.exec(text);
  if (!header) error();
  const pages = new Map(site.pages.map((p) => [String(p.id), p])),
    changes = [],
    seen = new Set();
  let i = header[0].length;
  const read = () => {
    const result = csvCell(text, i, error);
    i = result.next;
    return result.value;
  };
  const prefix = /(\d+),(\d+),/y;
  while (i < text.length) {
    prefix.lastIndex = i;
    const match = prefix.exec(text);
    if (!match || match[1] !== String(site.version) || seen.size >= 256)
      error();
    const p = pages.get(match[2]);
    if (
      !p ||
      seen.has(p.id) ||
      p.deleted ||
      p.restricted ||
      (p.resource?.type || "document") !== "document"
    )
      error();
    seen.add(p.id);
    i = prefix.lastIndex;
    const title = read();
    if (!title.trim() || text[i++] !== ",") error();
    const content = read();
    if (i < text.length) {
      if (text[i] === "\r") i++;
      if (text[i++] !== "\n") error();
    }
    if (title !== p.title || content !== p.content)
      changes.push({ p, title, content });
  }
  if (!seen.size) error();
  return changes;
}
function inventory(snapshot, media) {
  const { pages, templates, chunks, models, variables, ...settings } = snapshot;
  const graph = new Map(),
    assets = new Set(),
    roots = new Set();
  function connect(source, to) {
    if (!graph.has(source)) graph.set(source, new Set());
    graph.get(source).add(to);
  }
  function scan(source, value) {
    if (typeof value === "string") {
      for (const m of value.matchAll(/\/media\/(\d+)\b/g)) {
        const key = "media:" + m[1];
        assets.add(key);
        connect(source, key);
      }
    } else if (value && typeof value === "object")
      for (const item of Object.values(value)) scan(source, item);
  }
  for (const p of pages) {
    const key = "pages:" + p.id;
    roots.add(key);
    connect(key, "templates:" + p.template);
    for (const field of Object.keys(p.fields || {}))
      if (Object.hasOwn(variables || {}, field))
        connect(key, "variables:" + field);
    scan(key, p);
  }
  for (const [name, v] of Object.entries(models || {}))
    roots.add("templates:" + v.template);
  for (const [name, v] of Object.entries(variables || {})) {
    if (v.template) roots.add("templates:" + v.template);
    if (v.kind === "blocks")
      for (const option of v.options || [])
        roots.add("chunks:" + option.split("=")[0]);
    scan("variables:" + name, v);
  }
  for (const [name, value] of Object.entries(snapshot.settings || {}))
    scan("settings:" + name, value);
  for (const [name, set] of Object.entries(snapshot.block_library || {})) {
    scan("library:" + name, set.data);
    connect("variables:" + set.field, "library:" + name);
  }
  for (const template of Object.values(snapshot.themes || {}))
    roots.add("templates:" + template);
  scan("configuration", settings);
  const inventory = [];
  for (const [type, items] of Object.entries({ templates, chunks })) {
    for (const [name, source] of Object.entries(items)) {
      const key = type + ":" + name;
      inventory.push(key);
      if (!graph.has(key)) graph.set(key, new Set());
      for (const m of source.matchAll(/\[\[!?(\+\+|\*|~|@)?([\w-]+)/g)) {
        const type =
          { "++": "settings", "*": "variables", "~": "pages", "@": "packages" }[
            m[1]
          ] || "snippets";
        if (type === "variables" && !Object.hasOwn(variables || {}, m[2]))
          continue;
        if (
          type === "snippets" &&
          !Object.hasOwn(snapshot.snippets || {}, m[2])
        )
          continue;
        connect(key, type + ":" + m[2]);
      }
      scan(key, source);
      for (const m of source.matchAll(
        /\[\[!?\$([\w-]+)|&(?:tpl|activeTpl|chunk|then|else)\s*=\s*\x60([\w-]+)\x60/g,
      ))
        connect(key, "chunks:" + (m[1] || m[2]));
    }
  }
  const reachable = new Set(roots);
  for (const key of reachable)
    for (const edge of graph.get(key) || []) reachable.add(edge);
  const unused = inventory.filter(
    (k) => !reachable.has(k) && !Object.hasOwn(snapshot.element_files || {}, k),
  );
  for (const f of media)
    if (!assets.has("media:" + f.id)) unused.push("media:" + f.id);
  return { unused, graph, reachable };
}
async function unusedPanel() {
  const files = await action("media");
  const { unused } = inventory(site, files);
  const names = new Map(files.map((f) => ["media:" + f.id, f.name]));
  row(
    "@@candidates@@: " +
      unused.length +
      ". @@review_manually@@: @@dynamic_links@@, @@archives@@, @@external_sites_and_deployment_files_are_no@@. @@nothing_will_be_deleted@@.",
  );
  const query = document.createElement("input"),
    results = document.createElement("div");
  query.placeholder = "@@search@@ · @@first@@ 200 @@matches@@";
  list.append(query, results);
  query.oninput = () => {
    results.replaceChildren();
    for (const key of unused) {
      const text = key + " " + (names.get(key) || "");
      if (!text.toLowerCase().includes(query.value.toLowerCase())) continue;
      const line = document.createElement("p");
      line.textContent = text;
      results.append(line);
      if (results.childElementCount === 200) break;
    }
  };
  query.oninput();
}
function impact(graph, key, reverse = false) {
  const links = reverse ? new Map() : graph;
  if (reverse)
    for (const [a, edges] of graph)
      for (const b of edges) {
        if (!links.has(b)) links.set(b, new Set());
        links.get(b).add(a);
      }
  const depth = new Map([[key, 0]]);
  let cycle = false;
  for (const [a, d] of depth)
    for (const b of links.get(a) || []) {
      if (b === key) cycle = true;
      if (!depth.has(b)) depth.set(b, d + 1);
    }
  depth.delete(key);
  return { depth, cycle };
}
function impactPanel() {
  const { graph } = inventory(site, []);
  const keys = new Set(graph.keys());
  for (const edges of graph.values()) for (const k of edges) keys.add(k);
  const search = document.createElement("input"),
    results = document.createElement("div");
  search.placeholder = "@@example@@, chunks:Footer";
  list.append(search, results);
  function report(key, reverse) {
    search.value = key;
    results.replaceChildren();
    const { depth, cycle } = impact(graph, key, reverse);
    const p = document.createElement("p");
    p.textContent =
      (reverse ? "@@used_by@@: " : "@@depends_on@@: ") +
      depth.size +
      (cycle ? " · @@cycle_detected@@" : "") +
      " · @@first@@ 200, @@number_indicates_distance@@";
    results.append(p);
    button(results, reverse ? "@@depends_on@@" : "@@used_by@@", () =>
      report(key, !reverse),
    );
    let i = 0;
    for (const [target, d] of depth) {
      if (i++ >= 200) break;
      button(results, d + " · " + target, () => report(target, reverse));
    }
  }
  search.oninput = () => {
    results.replaceChildren();
    for (const k of keys)
      if (k.toLowerCase().includes(search.value.toLowerCase())) {
        button(results, k, () => report(k, true));
        if (results.childElementCount >= 100) break;
      }
  };
  search.oninput();
}
function brokenLinks(snapshot, report) {
  if (report.version !== snapshot.version)
    throw Error("@@site_version_changed@@");
  const paths = new Set(),
    prefixes = new Map(),
    notes = [],
    active = new Set();
  for (const [id, path, visible] of report.routes) {
    prefixes.set(id, path?.match(/^\/\/[^/]+/)?.[0] || "");
    if (visible) {
      paths.add(path);
      active.add(id);
    }
  }
  function check(key, source, prefix, markup) {
    if (markup)
      for (const m of source.matchAll(/\[\[!?~(\d+)\b/g))
        if (!active.has(+m[1])) notes.push([key, "#" + m[1]]);
    for (const m of source.matchAll(
      /\bhref\s*=\s*["'](\/(?!\/)[^"'\s]*)["']|\]\((\/(?!\/)[^\s)]*)/gi,
    )) {
      const path = (m[1] || m[2]).split(/[?#]/)[0];
      if (
        path.includes("[[") ||
        /^\/(?:admin|account|media|files)(?:\/|$)|^\/(?:sitemap\.xml|robots\.txt)$/.test(
          path,
        )
      )
        continue;
      if (paths.has(prefix + path)) continue;
      const target = snapshot.redirects?.[path]?.target;
      if (active.has(target) && prefixes.get(target) === prefix) continue;
      notes.push([key, prefix + path]);
    }
  }
  for (const p of snapshot.pages)
    if (!p.deleted)
      check("pages:" + p.id, p.content || "", prefixes.get(p.id) || "", false);
  for (const type of ["templates", "chunks"])
    for (const [name, source] of Object.entries(snapshot[type]))
      check(type + ":" + name, source, prefixes.get(1) || "", true);
  return notes;
}
async function linksPanel() {
  if (dirty) throw Error("@@save_changes_before_checking@@");
  const notes = brokenLinks(site, await action("link_audit"));
  row(
    "@@targets_unavailable_to_guests@@: " +
      notes.length +
      " · @@first@@ 250. @@check_permissions@@, @@dates_and_domains@@. @@shared_elements_are_checked_for_the_main_s@@.",
  );
  for (const [source, path] of notes.slice(0, 250)) {
    const r = row(source + " → " + path);
    if (source.startsWith("pages:"))
      button(r, "@@open@@", () => openPage(+source.slice(6)));
  }
}
async function preflightPanel() {
  const s = structuredClone(site);
  row("@@checking_workspace@@…");
  const report = JSON.parse(await api("preflight", s));
  const files = await action("media");
  if (!panel.open || $("#panel h2").textContent !== "@@preflight@@") return;
  list.replaceChildren();
  const { unused, graph } = inventory(s, files);
  const notes = brokenLinks(s, report);
  const known = new Set(files.map((f) => "media:" + f.id));
  const missing = [];
  for (const [key, links] of graph)
    for (const edge of links) {
      if (
        (edge.startsWith("chunks:") &&
          !Object.hasOwn(s.chunks, edge.slice(7))) ||
        (edge.startsWith("media:") && !known.has(edge))
      )
        missing.push(key + " → " + edge);
    }
  row(
    "@@save_validation_passed@@ · @@version@@ " +
      report.version +
      ". @@log_changes@@: " +
      report.count +
      ". @@nothing_saved@@.",
  );
  row(
    "@@no_element_references@@: " +
      unused.length +
      ". @@unavailable_internal_links@@: " +
      notes.length +
      ". @@missing_chunks_or_images@@: " +
      missing.length +
      ".",
  );
  row(
    "@@results_apply_to_the_submitted_copy@@. @@check_preview_and_schedule_separately@@.",
  );
  for (const m of missing.slice(0, 100)) row(m);
  for (const [key, path] of notes.slice(0, 100)) row(key + " → " + path);
  for (const [kind, target] of report.changes) row(kind + " · " + target);
}
function branchPanel() {
  if (dirty) {
    row("@@save_changes_before_transfer@@");
    return;
  }
  row(
    "@@up_to_2@@ 32 @@branches_and@@ 256 @@resources_2@@. @@the_file_will_include_unpublished_document@@. @@keep_it_private@@.",
  );
  const ids = document.createElement("input");
  ids.placeholder = "ID @@of_roots_separated_by_commas@@";
  list.append(ids);
  button(list, "@@export_branches@@", async () => {
    const roots = ids.value.split(",").map((s) => Number(s.trim()));
    const data = await api("v1/branches", {
      action: "export",
      version: site.version,
      roots,
    });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(
      new Blob([data], { type: "application/json" }),
    );
    a.download = "branches-" + site.version + ".json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  });
  const file = document.createElement("input"),
    target = document.createElement("input");
  target.type = "number";
  target.placeholder = "ID @@of_destination_section@@";
  file.type = "file";
  file.accept = ".json";
  list.append(target, file);
  button(list, "@@check_transfer@@", async () => {
    const source = file.files[0];
    if (!source || source.size > 8_000_000)
      throw Error("@@select_2@@ JSON @@to_2@@ 8 @@mb@@");
    const parent = Number(target.value),
      bundle = JSON.parse(await source.text());
    const request = { action: "import", parent, bundle, version: site.version };
    const plan = JSON.parse(await api("v1/branches", request));
    if (!file.isConnected || dirty) return;
    list.replaceChildren();
    renderImportTree(plan.pages, parent, plan);
    row(
      "ID: " +
        Object.entries(plan.ids)
          .map(([a, b]) => a + " → " + b)
          .join(", "),
    );
    row(
      "@@documents_will_be_saved_unpublished_and_ex@@. @@check_embedded_links@@, SEO, @@media@@, @@templates_and_permissions_manually@@. @@translations_unlinked@@.",
    );
    button(list, "@@save_branches@@", async () => {
      if (dirty || !confirm("@@save_new_resources_in_a_single_revision@@?")) return;
      await api("v1/branches", { ...request, approval: plan.approval });
      site = JSON.parse(await api("site"));
      acknowledge();
      permissions();
      panel.close();
      draw();
    });
  });
}
function replacementPlan(site, term, sub) {
  if (!term || term.length > 512 || sub.length > 4096)
    throw Error("@@enter_a_search_term_up_to@@ 512 @@and_replacement_up_to@@ 4096 @@characters@@");
  const result = [];
  let total = 0;
  for (const type of ["templates", "chunks", "snippets", "plugins"]) {
    for (const [name, before] of Object.entries(site[type] || {})) {
      if (
        Object.hasOwn(site.element_files || {}, type + ":" + name) ||
        !before.includes(term)
      )
        continue;
      let count = 0,
        pos = 0;
      while ((pos = before.indexOf(term, pos)) !== -1) {
        count++;
        pos += term.length;
      }
      total += before.length + count * (sub.length - term.length);
      if (result.length >= 64 || total > 2000000)
        throw Error("@@refine_your_query@@: @@to_2@@ 64 @@elements_and@@ 2 @@million_characters@@");
      result.push({
        type,
        name,
        before,
        count,
        after: before.replaceAll(term, () => sub),
      });
    }
  }
  return result;
}
function replacePanel() {
  if (dirty) {
    row("@@save_changes_before_search_and_replace@@");
    return;
  }
  const find = document.createElement("textarea"),
    sub = document.createElement("textarea");
  find.placeholder = "@@search_2@@ · @@case_sensitive@@";
  sub.placeholder = "@@replace_with@@";
  list.append(find, sub);
  const results = document.createElement("section");
  button(list, "@@show_matches@@", () => {
    results.replaceChildren();
    const matches = replacementPlan(site, find.value, sub.value);
    for (const item of matches) {
      const details = document.createElement("details"),
        title = document.createElement("summary"),
        toggle = document.createElement("input"),
        diff = document.createElement("div");
      toggle.type = "checkbox";
      item.toggle = toggle;
      title.textContent = item.type + ":" + item.name + " · " + item.count;
      title.prepend(toggle);
      details.ontoggle = () => {
        if (details.open) showChanges(diff, item.before, item.after);
        else diff.replaceChildren();
      };
      details.append(title, diff);
      results.append(details);
    }
    if (!matches.length) {
      results.textContent = "@@no_matches@@";
      return;
    }
    button(results, "@@send_selection_to_editor@@", async () => {
      const chosen = matches.filter((m) => m.toggle.checked);
      if (!chosen.length || dirty)
        throw Error("@@choose_matches_in_the_saved_workspace@@");
      const proposal = structuredClone(site);
      for (const m of chosen) proposal[m.type][m.name] = m.after;
      await api("preflight", proposal);
      if (!results.isConnected || dirty || !matches[0].toggle.isConnected)
        return;
      site = proposal;
      panel.close();
      changed();
      draw();
      statusText("@@review_changes_and_save_all@@");
    });
  });
  find.oninput = sub.oninput = () => results.replaceChildren();
  list.append(results);
}
function csvPanel() {
  if (dirty) {
    row("@@save_changes_before_exchange@@.");
    return;
  }
  row(
    "@@up_to_2@@ 256 @@existing_documents@@, 4 @@mb@@. UTF-8, @@comma@@, @@quotes_and_leading_apostrophes_required_fo@@. @@do_not_change_version_or@@ ID.",
  );
  const filter = document.createElement("input");
  filter.placeholder = "ID @@comma_separated@@ (@@empty@@ — @@all_documents@@)";
  list.append(filter);
  button(list, "@@export@@ CSV", () => {
    const ids = new Set(
      filter.value
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
    );
    const pages = site.pages.filter(
      (p) =>
        !p.deleted &&
        !p.restricted &&
        (p.resource?.type || "document") === "document" &&
        (!ids.size || ids.has(String(p.id))),
    );
    if (ids.size && ids.size !== pages.length)
      throw Error("@@check_the_list@@ ID @@documents@@");
    const a = document.createElement("a");
    a.href = URL.createObjectURL(
      new Blob([csvExport(site.version, pages)], {
        type: "text/csv;charset=utf-8",
      }),
    );
    a.download = "documents-" + site.version + ".csv";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  });
  const file = document.createElement("input");
  file.type = "file";
  file.accept = ".csv";
  list.append(file);
  const parent = document.createElement("input");
  parent.type = "number";
  parent.min = 1;
  parent.placeholder = "ID @@of_parent_for_new_documents@@";
  list.append(parent);
  row(
    "@@new_documents_2@@: key,parent,slug,template,title,content · @@parent_2@@ 0 @@means_selected_section@@",
  );
  button(list, "@@create_from@@ CSV", async () => {
    const source = file.files[0];
    if (!source || source.size > 4_000_000) throw Error("@@select_2@@ CSV @@to_2@@ 4 @@mb@@");
    const text = new TextDecoder("utf-8", { fatal: true }).decode(
      await source.arrayBuffer(),
    );
    if (!file.isConnected || dirty) return;
    const original = site,
      destination = Number(parent.value);
    const pages = csvNew(text, site, destination);
    const report = JSON.parse(
      await api("preflight", { ...site, pages: [...site.pages, ...pages] }),
    );
    if (!file.isConnected || dirty || original !== site) return;
    list.replaceChildren();
    const first = renderImportTree(pages, destination, report);
    button(list, "@@apply_to_editor@@ · " + pages.length + " @@new_documents@@", () => {
      if (dirty || original !== site) throw Error("@@site_changed@@");
      site.pages.push(...pages);
      openPage(first);
    });
  });
  button(list, "@@check@@ CSV", async () => {
    const source = file.files[0];
    if (!source || source.size > 4_000_000) throw Error("@@select_2@@ CSV @@to_2@@ 4 @@mb@@");
    const text = new TextDecoder("utf-8", { fatal: true }).decode(
      await source.arrayBuffer(),
    );
    if (!file.isConnected || dirty) return;
    const changes = csvChanges(text, site);
    if (!changes.length) throw Error("@@no_changes@@");
    list.replaceChildren();
    for (const { p, title, content } of changes) {
      row("#" + p.id + " · " + p.title + " → " + title);
      if (p.content !== content) {
        const details = document.createElement("details"),
          summary = document.createElement("summary"),
          body = document.createElement("pre");
        summary.textContent = "@@compare_text@@";
        body.textContent = p.content + "\n→\n" + content;
        details.append(summary, body);
        list.append(details);
      }
    }
    button(list, "@@apply_to_editor@@ · " + changes.length, () => {
      if (dirty || !changes.every((c) => site.pages.includes(c.p)))
        throw Error("@@site_changed@@");
      for (const { p, title, content } of changes)
        Object.assign(p, { title, content });
      panel.close();
      changed();
      draw();
      statusText("@@review_documents_and_save_all_changes@@");
    });
  });
}
