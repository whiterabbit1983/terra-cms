const fileSources = __FILE_SOURCES__;
async function extraTool(tool, reload) {
  if (tool === "access") return accessTools(reload);
  if (tool === "files")
    return browse(
      Object.hasOwn(fileSources, "local")
        ? "local"
        : Object.keys(fileSources)[0],
      "",
    );
  if (tool === "packages") return packageTools(reload);
  if (tool === "import") {
    row(
      "@@choose_a_site_snapshot_or_conversion_resul@@ MODX. @@editor_data_will_be_replaced@@. @@save_separately@@.",
    );
    selectFile(
      "@@load@@ JSON",
      async (file) => {
        const incoming = JSON.parse(await file.text());
        if (
          !incoming.pages?.some((p) => p.id === 1) ||
          !incoming.templates ||
          !incoming.chunks
        )
          throw Error("@@invalid_snapshot@@");
        incoming.version = site.version;
        for (const field of [
          "settings",
          "variables",
          "plugins",
          "snippets",
          "groups",
          "policies",
        ])
          incoming[field] ??= {};
        const response = await api("preview", { site: incoming, id: 1 });
        if (
          response === undefined ||
          !confirm("@@replace_editor_content@@?")
        )
          return;
        site = incoming;
        openPage(1);
      },
      ".json",
    );
    button(list, "@@export_snapshot@@", () => {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(
        new Blob([JSON.stringify(site, null, 2)], { type: "application/json" }),
      );
      a.download = "site-" + site.version + ".json";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 1000);
    });
  }
}
function selectFile(label, fn, accept = "") {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = accept;
  input.onchange = guarded(async () => {
    if (input.files[0]) await fn(input.files[0]);
  });
  row(label).append(input);
}

function configTransfer() {
  if (dirty) throw Error("@@save_site_changes_first@@.");
  const call = async (data) => JSON.parse(await api("v1/transfer", data));
  row(
    "@@only_transfer_trusted_files@@. @@check_source_and_public_settings_before_ap@@.",
  );
  button(list, "@@export@@ JSON", async () => {
    const bundle = await call({ action: "export" });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(
      new Blob([JSON.stringify(bundle)], { type: "application/json" }),
    );
    link.download = "terra-config.json";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  });
  const preview = document.createElement("div");
  selectFile(
    "@@check@@ JSON",
    async (file) => {
      preview.replaceChildren();
      if (file.size > 15 * 1024 * 1024) throw Error("@@file_larger_than@@ 15 @@mb@@");
      const request = {
        action: "merge",
        version: site.version,
        bundle: JSON.parse(await file.text()),
      };
      const { plan, approval } = await call(request);
      const pre = document.createElement("pre");
      pre.textContent = plan.join("\n") || "@@no_changes@@";
      preview.append(pre);
      if (plan.length)
        button(preview, "@@apply_changes@@", async () => {
          if (
            dirty ||
            !confirm(
              "@@add@@ (+) @@and_replace@@ (~) @@listed_objects@@? @@changes_take_effect_immediately_2@@.",
            )
          )
            return;
          await call({ ...request, approval });
          location.reload();
        });
    },
    ".json",
  );
  list.append(preview);
}

function accessTools(reload) {
  site.groups ??= {};
  site.policies ??= {};
  row(
    "@@resource_groups_include_selected_pages_and@@. @@outside_the_group_the_site_structure_is_vi@@, @@but_not_page_text_or_fields@@.",
  );
  const group = row("@@resource_group@@");
  const groupName = document.createElement("input");
  groupName.placeholder = "news";
  group.append(groupName);
  const roots = document.createElement("select");
  roots.multiple = true;
  roots.size = 5;
  for (const p of site.pages)
    roots.add(new Option("#" + p.id + " " + p.title, p.id));
  group.append(roots);
  function validateKey(key) {
    if (!/^[A-Za-z0-9_-]+$/.test(key) || key in Object.prototype)
      throw Error("@@enter_a_unique_latin_name@@");
  }
  function refresh() {
    changed();
    reload();
  }
  button(group, "@@apply@@", () => {
    const k = groupName.value.trim();
    validateKey(k);
    site.groups[k] = Array.from(roots.selectedOptions, (x) => Number(x.value));
    refresh();
  });
  for (const [name, ids] of Object.entries(site.groups)) {
    const r = row(name + " · #" + ids.join(", #"));
    button(r, "@@edit_2@@", () => {
      groupName.value = name;
      for (const opt of roots.options) opt.selected = ids.includes(+opt.value);
    });
    button(r, "@@remove@@", () => {
      delete site.groups[name];
      refresh();
    });
  }
  const policy = row("@@policy@@");
  const policyName = document.createElement("input");
  policyName.placeholder = "writers";
  policy.append(policyName);
  const groups = document.createElement("select");
  groups.multiple = true;
  groups.size = 4;
  groups.add(new Option("@@all_resources@@", "*"));
  for (const name of Object.keys(site.groups))
    groups.add(new Option(name, name));
  policy.append(groups);
  const scope = document.createElement("label"),
    contexts = document.createElement("select");
  contexts.multiple = true;
  contexts.id = "policyContexts";
  for (const p of site.pages)
    if (p.id === 1 || p.domain)
      contexts.add(
        new Option(
          "#" + p.id + " · " + (p.domain || "@@main_site@@"),
          String(p.id),
        ),
      );
  scope.append("@@contexts@@ (@@empty@@ — @@all_2@@)", contexts);
  policy.append(scope);
  const flags = {};
  for (const [grant, text] of Object.entries({
    read_all: "@@read_all_pages_in_selected_contexts@@",
    edit: "@@editing@@",
    create: "@@create_3@@",
    publish: "@@publication_and_address@@",
    trash: "@@trash@@",
    upload: "@@media_upload@@",
  })) {
    const label = document.createElement("label");
    const box = document.createElement("input");
    flags[grant] = box;
    box.type = "checkbox";
    label.append(box, text);
    policy.append(label);
  }
  button(policy, "@@apply@@", () => {
    const k = policyName.value.trim();
    validateKey(k);
    if (["root", "admin", "editor", "viewer"].includes(k))
      throw Error("@@reserved_role@@");
    site.policies[k] = {
      groups: Array.from(groups.selectedOptions, (x) => x.value),
      contexts: Array.from(contexts.selectedOptions, (x) => Number(x.value)),
      grants: Object.keys(flags).filter((g) => flags[g].checked),
    };
    refresh();
  });
  for (const [name, rights] of Object.entries(site.policies)) {
    const r = row(
      name +
        " · " +
        rights.groups.join(", ") +
        " · " +
        rights.grants.join(", ") +
        (rights.contexts?.length
          ? " · @@contexts@@: " + rights.contexts.join(", ")
          : ""),
    );
    button(r, "@@edit_2@@", () => {
      policyName.value = name;
      for (const opt of contexts.options)
        opt.selected = rights.contexts?.includes(Number(opt.value)) || false;
      for (const opt of groups.options)
        opt.selected = rights.groups.includes(opt.value);
      for (const k of Object.keys(flags))
        flags[k].checked = rights.grants.includes(k);
    });
    button(r, "@@remove@@", () => {
      delete site.policies[name];
      refresh();
    });
  }
  row("@@save_the_site@@, @@then_assign_the_policy_when_creating_a_use@@.");
}

async function packageTools(reload) {
  button(list, "@@site_themes@@", () => themePanel(reload)).id = "websiteThemes";
  button(list, "@@component_exchange@@", () => componentPanel(reload));
  const request = async (action, args = {}) =>
    JSON.parse(await api("packages", { action, ...args }));
  row(
    "@@only_install_trusted_packages@@. @@standard_installation_disables_the_package@@. @@joint_upgrade_activates_selected_versions@@.",
  );
  selectFile(
    "@@package@@",
    async (file) => {
      const pkg = JSON.parse(await file.text());
      if (
        !confirm(
          "@@install_or_replace@@ " + pkg.name + " " + pkg.version + "?",
        )
      )
        return;
      await request("install", { package: pkg });
      await reload();
    },
    ".json",
  );
  const requires = (pkg) =>
    Object.entries(pkg.requires || {})
      .map(([name, range]) => name + " " + range)
      .join(", ");
  button(list, "@@extension_catalog_and_updates@@", async () => {
    const entries = await request("catalog");
    list.replaceChildren();
    button(list, "← @@installed_2@@", reload);
    if (!entries.length)
      row(
        "@@catalog_is_empty@@. @@configure_2@@ TERRA_PACKAGE_CATALOG @@or@@ TERRA_REPOSITORY_URL @@on_server@@.",
      );
    const upgrades = new Set();
    if (entries.some((p) => p.newer))
      button(list, "@@check_joint_upgrade@@", async () => {
        const digests = [...upgrades];
        if (!digests.length)
          throw Error("@@select_versions_of_enabled_packages_and_de@@.");
        const { plan, approval } = await request("upgrade", { digests });
        const report = plan
          .map(
            (p) =>
              p.name +
              " " +
              p.from +
              " → " +
              p.to +
              " · " +
              (p.repository || "@@local@@") +
              "\n" +
              p.digest,
          )
          .join("\n");
        if (!confirm("@@upgrade_and_activate_code_immediately@@?\n" + report)) return;
        await request("upgrade", { digests, approval });
        await reload();
      });
    const grid = cardGrid("extensions");
    for (const pkg of entries) {
      const r = row(
        pkg.name +
          " " +
          pkg.version +
          (pkg.signed
            ? " · @@signature_verified@@ · " + pkg.repository
            : " · @@local_file@@") +
          " · " +
          pkg.events.join(", ") +
          (pkg.current ? " · @@installed_3@@ " + pkg.current : "") +
          (requires(pkg) ? " · @@requires@@ " + requires(pkg) : ""),
      );
      button(
        r,
        pkg.newer ? "@@refresh@@" : pkg.current ? "@@replace@@" : "@@install@@",
        async () => {
          if (
            !confirm(
              "@@install@@ " +
                pkg.name +
                " " +
                pkg.version +
                "? @@package_will_be_disabled@@. SHA-256 (Base64): " +
                pkg.digest,
            )
          )
            return;
          await request("select", { digest: pkg.digest });
          await reload();
        },
      );
      grid.append(r);
      if (pkg.newer) {
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.setAttribute(
          "aria-label",
          "@@include_in_plan@@ " + pkg.name + " " + pkg.version,
        );
        cb.onchange = () =>
          cb.checked ? upgrades.add(pkg.digest) : upgrades.delete(pkg.digest);
        r.prepend(cb);
      }
      if (!pkg.current && Object.keys(pkg.requires || {}).length)
        button(r, "@@with_dependencies@@", async () => {
          const { plan, approval } = await request("resolve", {
            digest: pkg.digest,
          });
          const lines = plan.map(
            (p) =>
              p.name +
              " " +
              p.version +
              (p.existing ? " (@@already_active@@)" : " · " + p.digest),
          );
          if (
            !confirm(
              "@@install_as_planned@@? @@new_packages_will_be_disabled@@. @@enable_in_order@@.\n" +
                lines.join("\n"),
            )
          )
            return;
          await request("resolve", { digest: pkg.digest, approval });
          await reload();
        });
    }
  });
  const installed = await request("list"),
    selected = new Set();
  if (installed.some((p) => p.previous && p.enabled))
    button(list, "@@check_joint_rollback@@", async () => {
      const names = [...selected];
      if (!names.length) throw Error("@@select_packages_to_roll_back@@.");
      const { plan, approval } = await request("rollback_group", { names });
      if (
        !confirm(
          "@@restore_and_activate_previous_versions@@?\n" +
            plan
              .map(
                (p) => p.name + " " + p.from + " → " + p.to + " · " + p.digest,
              )
              .join("\n"),
        )
      )
        return;
      await request("rollback_group", { names, approval });
      await reload();
    });
  for (const pkg of installed) {
    const r = row(
      pkg.name +
        " " +
        pkg.version +
        " · " +
        pkg.events.join(", ") +
        " · @@priority@@ " +
        pkg.priority +
        (requires(pkg) ? " · @@requires@@ " + requires(pkg) : ""),
    );
    button(r, pkg.enabled ? "@@disable@@" : "@@enable@@", async () => {
      await request("enable", { name: pkg.name, enabled: !pkg.enabled });
      await reload();
    });
    if (pkg.bundle)
      for (const update of pkg.previous ? [false, true] : [false])
        button(
          r,
          update ? "@@update_elements@@" : "@@install_elements@@",
          async () => {
            if (dirty) throw Error("@@save_site_changes@@");
            const data = { name: pkg.name, version: site.version, update };
            const review = JSON.parse(await api("packages/provision", data));
            list.replaceChildren();
            const options = row(
              "@@review_code@@. @@elements_will_be_saved_independently_of_th@@.",
            );
            const pre = document.createElement("pre");
            pre.style.whiteSpace = "pre-wrap";
            const summary = document.createElement("ol");
            for (const label of review.items) {
              const li = document.createElement("li");
              li.textContent = label;
              summary.append(li);
            }
            const details = document.createElement("details"),
              caption = document.createElement("summary");
            caption.textContent = "@@source_code_and_values@@";
            pre.textContent = JSON.stringify(
              update
                ? { before: review.previous, after: review.bundle }
                : review.bundle,
              null,
              2,
            );
            details.append(caption, pre);
            list.append(summary, details);
            if (review.conflicts.length) {
              row("@@conflicts@@: " + review.conflicts.join(", "));
              button(options, "@@back@@", reload);
              return;
            }
            button(options, "@@confirm_installation@@", async () => {
              if (dirty) throw Error("@@save_site_changes@@");
              await api("packages/provision", {
                ...data,
                approval: review.approval,
              });
              location.reload();
            });
            button(options, "@@cancel@@", reload);
          },
        );
    if (pkg.previous && pkg.enabled) {
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.setAttribute("aria-label", "@@joint_rollback@@ " + pkg.name);
      cb.onchange = () =>
        cb.checked ? selected.add(pkg.name) : selected.delete(pkg.name);
      r.prepend(cb);
    }
    if (pkg.previous)
      button(r, "@@roll_back_to@@ " + pkg.previous, async () => {
        if (
          !confirm(
            "@@replace_package_with_previous_version@@? @@enable_manually_after_rollback@@.",
          )
        )
          return;
        await request("rollback", { name: pkg.name });
        await reload();
      });
    button(r, "@@delete@@", async () => {
      const dependents = installed.filter((p) =>
        Object.hasOwn(p.requires, pkg.name),
      );
      if (dependents.length)
        throw Error(
          "@@dependent_packages@@: " + dependents.map((p) => p.name).join(", "),
        );
      if (
        confirm(
          "@@delete_package@@, @@its_data_and_previous_version@@? @@site_elements_and_pages_will_remain@@.",
        )
      ) {
        await request("remove", { name: pkg.name });
        await reload();
      }
    });
  }
}

async function browse(source, path) {
  const request = async (action, p = path, args = {}) =>
    JSON.parse(await api("files", { source, path: p, action, ...args }));
  const data = await request("list");
  list.replaceChildren();
  const r = row(source + " /" + path);
  const join = (name) => (path ? path + "/" : "") + name;
  const refresh = () => browse(source, path);
  if (path)
    button(r, "↑", () =>
      browse(source, path.split("/").slice(0, -1).join("/")),
    );
  const chooser = document.createElement("select");
  chooser.setAttribute("aria-label", "@@file_source@@");
  for (const [name, writable] of Object.entries(fileSources))
    chooser.add(new Option(name + (writable ? "" : " · @@read_2@@"), name));
  chooser.value = source;
  chooser.onchange = guarded(() => browse(chooser.value, ""));
  r.prepend(chooser);
  const search = document.createElement("input");
  search.type = "search";
  search.placeholder = "@@search_folder@@";
  r.append(search);
  search.oninput = () => {
    for (const entry of list.querySelectorAll("[data-file-name]"))
      entry.hidden = !entry.dataset.fileName
        .toLowerCase()
        .includes(search.value.trim().toLowerCase());
  };
  if (fileSources[source]) {
    if (!data.bucket)
      button(r, "＋ @@folder_2@@", async () => {
        const name = prompt("@@folder_name@@");
        if (name) {
          await request("mkdir", join(name));
          await refresh();
        }
      });
    selectFile("@@upload_up_to@@ 1 @@mb@@", async (file) => {
      if (file.size > 1000000) throw Error("@@file_larger_than@@ 1 @@mb@@");
      const result = await new Promise((ok, fail) => {
        const reader = new FileReader();
        reader.onload = () => ok(reader.result);
        reader.onerror = () => fail(reader.error);
        reader.readAsDataURL(file);
      });
      const dest = data.bucket
        ? prompt("@@object_path_from_root@@, @@including_folders@@", join(file.name))
        : join(file.name);
      if (!dest) return;
      await request("upload", dest, { data: result.split(",")[1] });
      await refresh();
    });
  }
  for (const item of data.items) {
    const full = join(item.name);
    const r = row((item.folder ? "▸ " : "") + item.name);
    r.dataset.fileName = item.name;
    if (item.folder) button(r, "@@open@@", () => browse(source, full));
    else
      button(r, "@@address_2@@", () =>
        prompt("@@file_path@@", "/files/" + source + "/" + full),
      );
    if (
      !item.folder &&
      $("#resourceKind")?.value === "static" &&
      /\.(md|txt|html?)$/i.test(full)
    ) {
      button(r, "@@select@@", () => {
        const target = $("#resourceTarget");
        target.value = source + "/" + full;
        target.dispatchEvent(new Event("input"));
        panel.close();
      });
    }
    if (fileSources[source] && (!data.bucket || !item.folder)) {
      button(r, "@@move@@", async () => {
        const dest = prompt("@@new_path_from_root@@", full);
        if (dest && dest !== full) {
          await request("move", full, { dest });
          await refresh();
        }
      });
      button(r, "@@delete@@", async () => {
        if (confirm("@@delete_permanently@@?")) {
          await request("delete", full);
          await refresh();
        }
      });
    }
  }
}
