function routeTools(reload) {
  button(list,"@@check_and_edit@@ SEO",seoPanel).id="seoBatch";
  button(list,"@@duplicates@@ SEO",()=>discoveryPanel("duplicates")).id="seoDuplicates";
  button(list,"@@no_incoming_links@@",()=>discoveryPanel("orphans")).id="seoOrphans";
  slugControls();
  const panel = row("@@indexing@@ · sitemap.xml @@and@@ robots.txt");
  panel.insertAdjacentHTML(
    "beforeend",
    '<select id="crawlRoot"></select><input id="crawlOrigin" placeholder="https://example.org"><textarea id="crawlRules" aria-label="robots.txt"></textarea>',
  );
  const root = $("#crawlRoot");
  for (const p of site.pages)
    if (p.id === 1 || p.domain)
      root.add(new Option(p.domain || "@@main_site@@", p.id));
  root.onchange = () => {
    const c = site.crawlers?.[root.value];
    $("#crawlOrigin").value = c?.origin || "";
    $("#crawlRules").value = c?.robots ?? "User-agent: *\nDisallow: /admin";
  };
  root.onchange();
  button(panel, "@@apply_indexing@@", () => {
    site.crawlers ??= {};
    const origin = $("#crawlOrigin").value.trim().replace(/\/$/, "");
    if (origin)
      site.crawlers[root.value] = { origin, robots: $("#crawlRules").value };
    else delete site.crawlers[root.value];
    changed();
    reload();
  });
  row(
    "@@leave_address_blank_to_disable_generation@@. @@row@@ Sitemap @@added_automatically@@. @@save_all_after_applying@@.",
  );
  site.redirects ??= {};
  site.error_pages ??= {};
  row(
    "@@active_pages_take_priority@@. @@target_must_be_published_and_accessible_on@@. @@to_apply_click@@ «@@save_all@@».",
  );
  function target(r, id) {
    const select = document.createElement("select");
    select.add(new Option("@@not_selected@@", ""));
    for (const p of site.pages)
      if (!p.deleted && p.resource?.type !== "weblink")
        select.add(new Option("#" + p.id + " · " + p.title, p.id));
    select.value = id || "";
    r.append(select);
    return select;
  }
  for (const code of [403, 404, 500]) {
    const select = target(row("@@error@@ " + code), site.error_pages[code]);
    select.onchange = () => {
      if (select.value) site.error_pages[code] = Number(select.value);
      else delete site.error_pages[code];
      changed();
    };
  }
  const r = row("@@old_path@@");
  r.insertAdjacentHTML(
    "beforeend",
    '<input id="oldPath" placeholder="/old/page.html"><select id="redirectCode"><option>301</option><option>302</option><option>307</option><option>308</option></select>',
  );
  const dest = target(r);
  dest.id = "redirectDest";
  button(r, "@@apply@@", () => {
    const path = $("#oldPath").value.trim();
    if (!path.startsWith("/") || !dest.value)
      throw Error("@@specify_path_and_page@@");
    site.redirects[path] = {
      status: Number($("#redirectCode").value),
      target: Number(dest.value),
    };
    changed();
    reload();
  });
  for (const [path, rule] of Object.entries(site.redirects)) {
    const line = row(rule.status + " · " + path + " → #" + rule.target);
    button(line, "@@edit_2@@", () => {
      $("#oldPath").value = path;
      $("#redirectCode").value = rule.status;
      dest.value = rule.target;
    });
    button(line, "@@delete@@", () => {
      delete site.redirects[path];
      changed();
      reload();
    });
  }
}

function dictionaryTools(locale = "ru") {
  list.replaceChildren();
  site.dictionaries ??= {};
  row(
    "@@page_language@@ → @@base_language@@ → ru. @@usage@@: [[%nav.home]]. @@to_apply_click@@ «@@save_all@@».",
  );
  const line = row("@@language@@");
  line.insertAdjacentHTML(
    "beforeend",
    '<input id="locale" placeholder="en-gb" maxlength="16"><input id="word" placeholder="nav.home" maxlength="100"><textarea id="translation" placeholder="@@translation@@"></textarea>',
  );
  $("#locale").value = locale;
  const entries = Object.entries(site.dictionaries);
  button(line, "@@apply@@", () => {
    const lang = $("#locale").value.trim().toLowerCase().replaceAll("_", "-"),
      key = $("#word").value.trim();
    if (
      !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(lang) ||
      !/^[a-zA-Z0-9_.-]+$/.test(key)
    )
      throw Error("@@check_language_code_and_key@@");
    const dict = Object.hasOwn(site.dictionaries, lang)
      ? site.dictionaries[lang]
      : {};
    site.dictionaries = {
      ...site.dictionaries,
      [lang]: { ...dict, [key]: $("#translation").value },
    };
    changed();
    dictionaryTools(lang);
  });
  const filter = row("@@languages@@");
  for (const [lang] of entries)
    button(filter, lang, () => dictionaryTools(lang)).classList.toggle(
      "active",
      lang === locale,
    );
  const keys = new Set(entries.flatMap(([, dict]) => Object.keys(dict)));
  for (const key of [...keys].sort()) {
    const dict = Object.hasOwn(site.dictionaries, locale)
      ? site.dictionaries[locale]
      : {};
    const own = Object.hasOwn(dict, key);
    const r = row(key + " · " + (own ? dict[key] : "@@no_translation@@"));
    button(r, own ? "@@edit_2@@" : "@@translate@@", () => {
      $("#locale").value = locale;
      $("#word").value = key;
      $("#translation").value = own ? dict[key] : "";
      $("#translation").focus();
    });
    if (own)
      button(r, "@@delete@@", () => {
        delete dict[key];
        if (!Object.keys(dict).length) delete site.dictionaries[locale];
        changed();
        dictionaryTools(locale);
      });
  }
}

function siteContexts(reload) {
  site.contexts ??= {};
  row(
    "@@context_roots@@ — @@home_or_top_level_pages_with_a_domain@@. @@a_draft_will_be_created_for_the_new_contex@@. @@save_all_to_apply@@.",
  );
  const form = row("@@context@@");
  form.insertAdjacentHTML(
    "beforeend",
    '<select id="contextRoot"><option value="">@@new_page@@</option></select><input id="contextName" placeholder="@@title_3@@"><input id="contextHost" placeholder="example.org"><input id="contextLang" placeholder="@@language@@"><label><input id="isolated" type="checkbox">@@own_settings_only@@</label><label><input id="disabledContext" type="checkbox">@@disabled@@</label>',
  );
  const root = $("#contextRoot");
  for (const p of site.pages)
    if (
      (p.id === 1 || p.parent === 1) &&
      p.resource?.type !== "weblink" &&
      (!p.deleted || site.contexts[p.id])
    )
      root.add(new Option("#" + p.id + " " + p.title, p.id));
  root.onchange = () => {
    const page = site.pages.find((p) => p.id === Number(root.value)),
      ctx = site.contexts[root.value];
    $("#contextName").value = ctx?.name || page?.title || "";
    $("#contextHost").value = page?.domain || "";
    $("#contextLang").value = page?.lang || "";
    $("#isolated").checked = ctx?.isolated ?? !page;
    $("#disabledContext").checked = !!ctx?.disabled;
  };
  root.onchange();
  button(form, "@@apply@@", () => {
    const name = $("#contextName").value.trim(),
      domain = $("#contextHost").value.trim().toLowerCase();
    if (!name || (!domain && root.value !== "1"))
      throw Error("@@enter_title_and_domain@@");
    if (
      domain &&
      site.pages.some((p) => p.id !== Number(root.value) && p.domain === domain)
    )
      throw Error("@@domain_already_in_use@@");
    let page = site.pages.find((p) => p.id === Number(root.value));
    if (!page) {
      const id = Math.max(...site.pages.map((p) => p.id)) + 1;
      page = {
        id,
        parent: 1,
        slug: "context-" + id,
        title: name,
        content: "",
        template: site.pages.find((p) => p.id === 1).template,
        fields: {},
        published: false,
        menu: false,
        audience: [],
      };
      site.pages.push(page);
    }
    page.domain = domain;
    page.lang = $("#contextLang").value.trim();
    site.contexts[page.id] = {
      name,
      isolated: $("#isolated").checked,
      disabled: $("#disabledContext").checked,
    };
    changed();
    draw();
    reload();
  }).id = "applyContext";
  for (const [id, c] of Object.entries(site.contexts)) {
    const p = site.pages.find((p) => p.id === Number(id));
    const r = row(
      c.name +
        " · " +
        (p?.domain || "@@main_site@@") +
        (c.disabled ? " · @@disabled_2@@" : ""),
    );
    button(r, "@@edit_2@@", () => {
      root.value = id;
      root.onchange();
    });
    if (p) {
      button(r, "@@settings@@", () => contextTools(p));
      button(r, "@@go_to_page@@", () => {
        panel.close();
        key = p.id;
        tab = "pages";
        draw();
      });
    }
    button(r, "@@remove_profile@@", () => {
      if (
        !confirm(
          "@@domain_and_pages_will_remain@@. @@disabling_and_settings_isolation_will_be_r@@. @@continue@@?",
        )
      )
        return;
      delete site.contexts[id];
      changed();
      reload();
    });
  }
}
function translationTools(p) {
  workspacePanel("@@translations@@ · " + p.title);
  const pages = site.pages.filter((x) => !x.deleted && !x.restricted),
    byId = new Map(pages.map((x) => [x.id, x]));
  function lang(x) {
    while (x && !x.lang && !x.domain && x.id !== 1) x = byId.get(x.parent);
    return (x?.lang || "ru").toLowerCase().replaceAll("_", "-");
  }
  const group = p.fields.translation;
  const members = group
    ? pages.filter((x) => x.fields.translation === group)
    : [p];
  const used = new Set(members.map(lang));
  const options = pages.filter((x) => !used.has(lang(x)));
  const missing = [...new Set(options.map(lang))];
  row(
    "@@language@@: " +
      lang(p) +
      " · @@missing@@: " +
      (missing.join(", ") || "@@none@@") +
      ". @@save_the_entire_site_after_changes@@.",
  );
  function link(x) {
    const id = group || "tr-" + crypto.randomUUID();
    p.fields.translation = id;
    x.fields.translation = id;
    changed();
    panel.close();
    draw();
    translationTools(p);
  }
  for (const x of members) {
    const line = row(
      lang(x) +
        " · #" +
        x.id +
        " " +
        x.title +
        (x.published ? "" : " · @@draft@@"),
    );
    if (x !== p)
      button(line, "@@open@@", () => {
        panel.close();
        key = x.id;
        draw();
      });
    if (group)
      button(line, "@@unlink@@", () => {
        delete x.fields.translation;
        changed();
        panel.close();
        draw();
        translationTools(p);
      });
  }
  for (const create of [false, true]) {
    const line = row(create ? "@@parent_of_new_translation@@" : "@@existing_translation@@");
    const select = document.createElement("select");
    select.id = create ? "translationParent" : "translationTarget";
    line.append(select);
    for (const x of options)
      if (create || !x.fields.translation)
        select.add(new Option(lang(x) + " · #" + x.id + " " + x.title, x.id));
    button(line, create ? "@@create_draft@@" : "@@link@@", () => {
      const target = byId.get(+select.value);
      if (!target) return;
      if (!create) return link(target);
      if (
        !confirm(
          "@@copy_text_and_fields_to_another_branch@@? @@check_inherited_permissions_before_publish@@.",
        )
      )
        return;
      const id = Math.max(...site.pages.map((x) => x.id)) + 1;
      const copy = {
        ...structuredClone(p),
        id,
        parent: target.id,
        slug: "translation-" + id,
        lang: "",
        domain: "",
        published: false,
        start: 0,
        end: 0,
        menu: false,
        seo: {},
      };
      site.pages.push(copy);
      link(copy);
    }).disabled =
      !select.length ||
      (create && (p.resource?.type || "document") !== "document");
  }
}
function preferenceTools(reload) {
  const specs = (site.setting_specs ??= {});
  const header = row(
    "@@public_values@@ [[++@@key@@]]. @@never_store_passwords_or_access_keys_here@@.",
  );
  header.insertAdjacentHTML(
    "beforeend",
    '<input id="prefKey" placeholder="@@key_2@@"><input id="prefGroup" placeholder="@@group@@"><input id="prefLabel" placeholder="@@caption@@"><select id="prefKind"><option value="text">@@row@@</option><option value="textarea">@@text@@</option><option value="number">@@number@@</option><option value="checkbox">@@checkbox@@</option><option value="date">@@date@@</option><option value="color">@@color@@</option><option value="image">@@image@@</option></select><label><input id="prefRequired" type="checkbox"> @@required@@</label>',
  );
  button(header, "@@configure@@", () => {
    const k = $("#prefKey").value.trim();
    if (!/^[a-zA-Z0-9_-]+$/.test(k) || k in Object.prototype)
      throw Error("@@check_key@@");
    specs[k] = {
      group: $("#prefGroup").value.trim() || "@@general@@",
      label: $("#prefLabel").value.trim() || k,
      kind: $("#prefKind").value,
      required: $("#prefRequired").checked,
    };
    site.settings[k] ??= specs[k].kind === "checkbox" ? "0" : "";
    changed();
    reload();
  }).id = "applyPref";
  let last = "";
  for (const [key, s] of Object.entries(specs).sort((a, b) =>
    a[1].group.localeCompare(b[1].group, "ru"),
  )) {
    if (last !== s.group) {
      last = s.group;
      const h = document.createElement("h3");
      h.textContent = last;
      list.append(h);
    }
    const line = row(
      s.label + (s.required ? " *" : "") + " · [[++" + key + "]]",
    );
    if (s.kind === "image") {
      const input = document.createElement("input");
      input.value = site.settings[key] || "";
      input.placeholder = "/media/1";
      input.oninput = () => {
        site.settings[key] = input.value;
        changed();
      };
      line.append(input);
      button(line, "@@select@@", async () => {
        const files = await action("media");
        list.replaceChildren();
        button(row("@@images_2@@"), "@@back@@", reload);
        for (const f of files)
          button(row(f.name), "@@select@@", () => {
            site.settings[key] = "/media/" + f.id;
            changed();
            reload();
          });
      });
    } else
      line.append(
        tvControl({ fields: site.settings }, key, {
          kind: s.kind,
          options: [],
        }),
      );
    button(line, "@@properties@@", () => {
      $("#prefKey").value = key;
      $("#prefGroup").value = s.group;
      $("#prefLabel").value = s.label;
      $("#prefRequired").checked = s.required;
      $("#prefKind").value = s.kind;
      $("#prefKey").focus();
    });
    button(line, "@@remove_type@@", () => {
      delete specs[key];
      changed();
      reload();
    });
  }
}
function contextTools(page) {
  if (!panel.open) workspacePanel("@@branch_settings@@ · #" + page.id);
  list.replaceChildren();
  row(
    "@@values_apply_to_this_page_and_its_descenda@@. @@an_empty_value_overrides_the_parent@@. @@to_apply_click@@ «@@save_all@@».",
  );
  const settings = site.context_settings || {};
  const values = new Map(Object.entries(settings[page.id] || {}));
  const inherited = new Map(
    Object.entries(site.settings || {}).map(([k, v]) => [
      k,
      { v, source: "@@site@@" },
    ]),
  );
  let parent = site.pages.find((p) => p.id === page.parent);
  const chain = [];
  while (parent && !chain.includes(parent)) {
    chain.unshift(parent);
    parent = site.pages.find((p) => p.id === parent.parent);
  }
  for (const p of chain) {
    if (site.contexts?.[p.id]?.isolated) inherited.clear();
    for (const [k, v] of Object.entries(settings[p.id] || {}))
      inherited.set(k, { v, source: "#" + p.id });
  }
  if (site.contexts?.[page.id]?.isolated) inherited.clear();
  const line = row("@@key_and_value@@");
  line.insertAdjacentHTML(
    "beforeend",
    '<input id="contextKey" placeholder="site_name"><input id="contextValue" placeholder="@@value@@">',
  );
  function update() {
    site.context_settings ??= {};
    if (values.size)
      site.context_settings[page.id] = Object.fromEntries(values);
    else delete site.context_settings[page.id];
    changed();
    contextTools(page);
  }
  button(line, "@@apply@@", () => {
    const k = $("#contextKey").value.trim();
    if (!/^[A-Za-z0-9_-]+$/.test(k))
      throw Error("@@use_a_latin_key_with_no_spaces@@");
    values.set(k, $("#contextValue").value);
    update();
  });
  for (const k of new Set([...values.keys(), ...inherited.keys()])) {
    const own = values.has(k);
    const v = own ? values.get(k) : inherited.get(k).v;
    const r = row(
      "[[++" +
        k +
        "]] · " +
        (own ? "@@here@@" : inherited.get(k).source) +
        " · " +
        v,
    );
    button(r, own ? "@@edit_2@@" : "@@override@@", () => {
      $("#contextKey").value = k;
      $("#contextValue").value = v;
    });
    if (own)
      button(r, "@@inherit@@", () => {
        values.delete(k);
        update();
      });
  }
}
