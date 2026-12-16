// Manager roles and public visitor memberships are deliberately independent.
function showPassword(key, message) {
  list.replaceChildren();
  const input = document.createElement("input");
  input.readOnly = true;
  input.value = key;
  row(
    message + " @@copy_password_now@@: @@it_will_not_be_shown_again@@.",
  ).append(input);
  input.select();
}
function passwordTools() {
  if (__MAIL_ENABLED__)
    list.insertAdjacentHTML(
      "beforeend",
      '<a href="/account/recovery?manager&bind" target="_blank" rel="noopener">@@verify_email_for_password_recovery@@</a>',
    );
  const r = row(
    "@@save_changes_before_changing_password@@. @@all_manager_sessions_will_end@@.",
  );
  const input = document.createElement("input");
  input.type = "password";
  input.placeholder = "@@current_password@@";
  input.autocomplete = "current-password";
  r.append(input);
  button(r, "@@get_new_password@@", async () => {
    const { key } = JSON.parse(
      await api("password", { password: input.value }),
    );
    showPassword(key, "@@sessions_ended@@.");
    button(list, "@@sign_in_again_2@@", () => location.reload());
  });
}
function resetButton(r, kind, name) {
  button(r, "@@reset_password@@", async () => {
    if (!confirm("@@replace_password_and_end_all_sessions@@: " + name + "?"))
      return;
    const { key } = JSON.parse(await api("reset", { kind, name }));
    showPassword(key, "@@new_password@@: " + name + ".");
  });
}

async function sessionTools(reload) {
  const format = (ts) => new Date(ts * 1000).toLocaleString("ru");
  button(
    row("@@logins_in_the_last@@ 12 @@hours@@. @@activity_updates_once_a_minute@@."),
    "@@refresh@@",
    reload,
  );
  for (const entry of JSON.parse(await api("sessions", { action: "list" }))) {
    const type = entry.kind === "manager" ? "@@manager@@" : "@@visitor@@";
    const r = row(
      type +
        " · " +
        entry.name +
        " · @@login@@ " +
        format(entry.started) +
        " · @@activity@@ " +
        format(entry.seen),
    );
    if (entry.current) r.append("@@current@@");
    else
      button(r, "@@end_3@@", async () => {
        if (!confirm("@@end_this_session@@: " + entry.name + "?")) return;
        await api("sessions", { action: "revoke", id: entry.id });
        await reload();
      });
  }
}

async function downloadTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("downloads", { action, ...args }));
  row(
    "@@download_after_login_via@@ /account @@for_members_of_at_least_one_listed_group@@. @@page_permissions_do_not_apply@@. @@changes_apply_immediately@@.",
  );
  const upload = row("@@up_to_2@@ 1 @@mb@@");
  upload.insertAdjacentHTML(
    "beforeend",
    '<input type="file" id="privateFile" aria-label="@@file@@"><input id="privateGroups" aria-label="@@groups_3@@" placeholder="@@comma_separated_groups@@">',
  );
  button(upload, "@@load@@", async () => {
    const file = $("#privateFile").files[0];
    const groups = groupNames($("#privateGroups").value);
    if (!groups.length || !file?.size || file.size > 1000000)
      throw Error("@@specify_groups_and_a_nonempty_file_up_to@@ 1 @@mb@@");
    const data = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result.split(",")[1]);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });
    await request("upload", { name: file.name, data, groups });
    await reload();
  });
  for (const { id, name, groups, size } of await request("list")) {
    const r = row(name + " · " + Math.ceil(size / 1000) + " @@kb@@");
    const input = document.createElement("input");
    input.value = groups.join(", ");
    input.setAttribute("aria-label", "@@groups_3@@: " + name);
    r.append(input);
    button(r, "@@edit_access@@", async () => {
      await request("assign", { id, groups: groupNames(input.value) });
      await reload();
    });
    button(r, "@@delete@@", async () => {
      if (confirm("@@delete@@ " + name + " @@permanently@@?")) {
        await request("delete", { id });
        await reload();
      }
    });
    const link = document.createElement("input");
    link.value = "/account/download/" + id;
    link.readOnly = true;
    link.setAttribute("aria-label", "@@link_2@@: " + name);
    link.onclick = () => link.select();
    link.style.width = "100%";
    r.append(link);
  }
}

function groupNames(input) {
  return [
    ...new Set(
      input
        .split(",")
        .map((g) => g.trim())
        .filter(Boolean),
    ),
  ];
}

function pageAudience(page, anchor) {
  const groups = page.audience || [];
  const ancestors = [];
  let parent = site.pages.find((p) => p.id === page.parent);
  const seen = new Set();
  while (parent && !seen.has(parent.id)) {
    seen.add(parent.id);
    if (parent.audience?.length)
      ancestors.push(parent.title + ": " + parent.audience.join(" / "));
    parent = site.pages.find((p) => p.id === parent.parent);
  }
  if (role !== "admin" && !ancestors.length && !groups.length) return;
  const block = document.createElement("section");
  block.className = "audience";
  anchor.before(block);
  const hint = document.createElement("small");
  hint.textContent = ancestors.length
    ? "@@inherited_restrictions@@: " + ancestors.reverse().join(" → ")
    : "@@no_parent_restrictions@@";
  if (role === "admin") {
    block.innerHTML =
      '<div class="row"><label>@@visitor_access@@<select id="accessMode"><option value="inherit">@@inherit_from_parent@@</option><option value="members">@@signed_in_only@@</option><option value="groups">@@listed_groups@@</option></select></label><label>@@comma_separated_groups@@<input id="audience" placeholder="@@customers@@, @@partners@@"></label></div>';
    const mode = $("#accessMode"),
      input = $("#audience");
    mode.value = groups.includes("*")
      ? "members"
      : groups.length
        ? "groups"
        : "inherit";
    input.value = groups.filter((g) => g !== "*").join(", ");
    input.parentElement.hidden = mode.value !== "groups";
    mode.onchange = input.oninput = () => {
      input.parentElement.hidden = mode.value !== "groups";
      const names = groupNames(input.value);
      // An incomplete restriction must fail validation rather than publish to everyone.
      page.audience =
        mode.value === "members"
          ? ["*"]
          : mode.value === "groups"
            ? names.length
              ? names
              : [""]
            : [];
      changed();
    };
    const note = document.createElement("small");
    note.textContent =
      "@@restriction_applies_to_entire_branch@@. @@files_and_images_at_direct_urls_remain_pub@@.";
    block.append(note, document.createElement("br"));
  } else {
    block.append(
      "@@visitor_access@@: " + (groups.join(", ") || "@@inherit_2@@"),
      document.createElement("br"),
    );
  }
  block.append(hint);
}

async function registrationTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("registration", { action, ...args }));
  const { enabled, items, automatic } = await request("list");
  const header = row(
    "@@applications_via@@ /account: " +
      (enabled ? "@@open_2@@" : "@@closed@@") +
      " · @@pending_2@@: " +
      items.length,
  );
  button(
    header,
    enabled ? "@@close_registration@@" : "@@open_registration@@",
    async () => {
      await request("configure", { enabled: !enabled });
      await reload();
    },
  ).id = "registrationToggle";
  button(
    header,
    automatic ? "@@enable_moderation@@" : "@@allow_automatic_registration@@",
    async () => {
      if (
        !automatic &&
        !confirm(
          "@@new_visitors_will_immediately_gain_access@@. @@continue@@?",
        )
      )
        return;
      await request("mode", { automatic: !automatic });
      await reload();
    },
  ).id = "signupMode";
  if (items.length)
    row(
      "@@verify_applicant_identity_before_approval@@. @@even_without_groups_a_visitor_gains_access@@.",
    );
  for (const { id, name, created } of items) {
    const r = row(name + " · " + new Date(created * 1000).toLocaleString("ru"));
    const input = document.createElement("input");
    input.placeholder = "@@comma_separated_groups@@";
    r.append(input);
    button(r, "@@approve_2@@", async () => {
      if (!confirm("@@allow_login@@: " + name + "?")) return;
      await request("approve", { id, groups: groupNames(input.value) });
      await reload();
    });
    button(r, "@@reject@@", async () => {
      if (!confirm("@@delete_application@@: " + name + "?")) return;
      await request("reject", { id });
      await reload();
    });
  }
}

async function visitorTools(reload) {
  const request = async (action, args = {}) =>
    JSON.parse(await api("visitors", { action, ...args }));
  row(
    "@@visitors_sign_in_via@@ /account. @@they_have_no_manager_access@@. @@changes_apply_immediately_2@@.",
  );
  list.insertAdjacentHTML(
    "beforeend",
    '<div id="invite" class="row"><input id="visitorName" placeholder="@@login_name@@" autocomplete="off"><input id="visitorGroups" placeholder="@@comma_separated_groups@@"></div>',
  );
  await registrationTools(reload);
  const config = row(
    '@@my_account@@ · JSON. @@example_2@@: {"fields":{"city":"text"},"signup":["city"]}. @@save_via@@ «@@save_all@@»',
  );
  const source = document.createElement("textarea");
  source.id = "communityConfig";
  source.value = JSON.stringify(site.community || {}, null, 2);
  config.append(source);
  button(config, "@@prepare_settings@@", () => {
    const v = JSON.parse(source.value);
    if (!v || Array.isArray(v) || typeof v !== "object")
      throw Error("@@object_required@@");
    site.community = v;
    changed();
  });
  const invite = $("#invite");
  button(invite, "@@create@@", async () => {
    const name = $("#visitorName").value.trim();
    const groups = groupNames($("#visitorGroups").value);
    const v = await request("create", { name, groups });
    await reload();
    const key = document.createElement("input");
    key.readOnly = true;
    key.value = v.key;
    key.id = "visitorKey";
    const line = row(
      "@@password_for@@ " +
        name +
        " · @@copy_now@@, @@it_will_not_be_shown_again_2@@",
    );
    line.append(key);
    list.prepend(line);
    key.select();
  });
  for (const visitor of await request("list")) {
    const r = row(visitor.name);
    resetButton(r, "visitor", visitor.name);
    const groups = document.createElement("input");
    groups.placeholder = "@@no_groups@@";
    groups.value = visitor.groups.join(", ");
    r.append(groups);
    button(r, "@@edit_groups@@", async () => {
      await request("assign", {
        name: visitor.name,
        groups: groupNames(groups.value),
      });
      await reload();
    });
    button(r, "@@revoke_access@@", async () => {
      if (confirm("@@delete_account@@ " + visitor.name + "?")) {
        await request("revoke", { name: visitor.name });
        await reload();
      }
    });
  }
}
