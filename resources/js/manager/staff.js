async function staff(action, values = {}) {
  return JSON.parse(await api("staff", { action, ...values }));
}
function staffPanel(title) {
  list.replaceChildren();
  $("#panel h2").textContent = title;
  if (!panel.open) panel.showModal();
}
async function staffActivity() {
  const { recent, online, tasks, total } = await staff("activity");
  staffPanel("@@editorial_activity@@");
  const stamp = (ts) => new Date(ts * 1000).toLocaleString();
  button(list, "@@refresh@@", staffActivity);
  row("@@working_copies@@: " + tasks.length + " @@of@@ " + total + " · @@failures_first@@");
  for (const t of tasks) {
    const r = row(
      "#" +
        t.page +
        " · " +
        t.state +
        " · " +
        t.author +
        " → " +
        (t.assignee || "—") +
        (t.due ? " · " + stamp(t.due) : "") +
        (t.failed ? " · @@failure@@" : ""),
    );
    button(r, "@@open@@", () => editorial(t.page));
  }
  row("@@active_sessions_over@@ 15 @@minutes@@ · @@to_2@@ 50 @@staff_2@@");
  for (const [name, count, seen] of online)
    row(name + " · " + count + " · " + stamp(seen));
  row("@@editorial_actions_over@@ 7 @@days@@ · @@to_2@@ 100 @@groups_2@@");
  for (const [name, action, count, last] of recent)
    row(name + " · " + action + " × " + count + " · " + stamp(last));
}
async function staffHistory(before) {
  const events = await staff("history", { before });
  staffPanel("@@permission_history@@");
  button(list, "@@staff_groups@@", staffDirectory);
  for (const [, ts, actor, action, detail] of events)
    row(
      new Date(ts * 1000).toLocaleString() +
        " · " +
        actor +
        " · " +
        action +
        " · " +
        detail,
    );
  if (events.length === 50)
    button(list, "@@earlier_2@@", () => staffHistory(events.at(-1)[0]));
}
async function staffDirectory() {
  const { groups, members, token, gates, rights, cover } = await staff(
    "directory",
    {
      command: { op: "list" },
    },
  );
  staffPanel("@@staff_groups@@");
  button(list, "@@permission_history@@", () => staffHistory()).id = "staffHistory";
  const check = row("@@check_role_on_page@@"),
    rolePick = document.createElement("select"),
    page = document.createElement("input"),
    result = document.createElement("output");
  for (const name of [
    "editor",
    "viewer",
    "admin",
    ...Object.keys(site.policies || {}),
  ])
    rolePick.add(new Option(name, name));
  page.type = "number";
  page.min = 1;
  page.value = 1;
  page.setAttribute("aria-label", "ID @@of_page@@");
  check.append(rolePick, page);
  button(check, "@@check_role@@", async () => {
    result.textContent = "";
    const role = rolePick.value,
      id = Number(page.value);
    const data = await staff("inspect", { role, page: id });
    result.textContent =
      role +
      " #" +
      id +
      " · " +
      Object.entries({
        read: "@@read_3@@",
        edit: "@@modify@@",
        publish: "@@publication@@",
        mandatory: "@@mandatory_review@@",
      })
        .map(([k, v]) => v + ": " + (data[k] ? "@@yes_2@@" : "@@none@@"))
        .join(" · ");
  });
  check.append(result);
  const labels = {
    media: "@@media_library@@",
    upload: "@@loading@@",
    files: "@@files@@",
    direct: "@@direct_write@@",
    editorial: "@@editorial@@",
    team: "@@collaboration@@",
    drafts: "@@autosaves@@",
  };
  const table = document.createElement("table");
  table.id = "staffMatrix";
  const head = table.insertRow();
  for (const name of ["@@staff_member@@", ...gates.map((g) => labels[g])])
    head.insertCell().textContent = name;
  for (const [name, { allowed, inherited }] of Object.entries(rights)) {
    const r = table.insertRow();
    r.insertCell().textContent = name;
    for (const g of gates) {
      const c = r.insertCell();
      c.textContent = members[name][2].blocked
        ? "@@lock@@"
        : allowed[g]
          ? "✓"
          : inherited.includes(g)
            ? "@@group@@"
            : members[name][2].deny.includes(g)
              ? "@@personal@@"
              : "@@role@@";
    }
  }
  const wrap = document.createElement("div");
  wrap.style.overflow = "auto";
  wrap.append(table);
  row(
    "✓ — @@feature_access@@, @@permissions_for_specific_pages_and_actions@@",
  );
  list.append(wrap);
  async function apply(op, params) {
    await staff("directory", { command: { op, token, ...params } });
    await staffDirectory();
  }
  function restrictions(label, deny, save) {
    const r = row(label),
      inputs = gates.map((g) => {
        const box = document.createElement("input"),
          l = document.createElement("label");
        box.type = "checkbox";
        box.checked = deny.includes(g);
        box.value = g;
        l.append(box, "@@deny@@ " + labels[g]);
        r.append(l);
        return box;
      });
    button(r, "@@save_restrictions@@", () =>
      save(inputs.filter((b) => b.checked).map((b) => b.value)),
    );
  }
  for (const [path, group] of Object.entries(groups))
    restrictions(path, group.deny, (deny) => apply("policy", { path, deny }));
  const select = (team) => {
    const el = document.createElement("select");
    el.add(new Option("@@no_group@@", ""));
    for (const path of Object.keys(groups)) el.add(new Option(path, path));
    el.value = team;
    return el;
  };
  const bar = row("@@parent@@"),
    parent = select("");
  bar.append(parent);
  button(bar, "@@create_group@@", async () => {
    const name = prompt("@@group_name@@");
    if (name)
      await apply("create", {
        path: [parent.value, name].filter(Boolean).join("/"),
      });
  });
  button(bar, "@@delete_empty_folder@@", () => apply("remove", { path: parent.value }));
  for (const [owner, [role, team, rules]] of Object.entries(members)) {
    const r = row(owner + " · " + role),
      group = select(team);
    r.append(group);
    const set = (field, params) =>
      apply("set", { owner, patch: { field, ...params } });
    button(r, rules.blocked ? "@@unblock@@" : "@@block@@", async () => {
      if (
        confirm(
          (rules.blocked
            ? "@@restore_access@@: "
            : "@@end_sessions_and_block@@: ") +
            owner +
            "?",
        )
      )
        await set("block", { blocked: !rules.blocked });
    });
    const cap = document.createElement("select");
    cap.add(new Option("@@unlimited_sessions@@", "0"));
    for (let i = 1; i <= 16; i++) cap.add(new Option("@@sessions_2@@: " + i, i));
    cap.value = rules.sessions;
    r.append(cap);
    button(r, "@@session_limit@@", async () => {
      if (confirm("@@end_excess_sessions@@?"))
        await set("limit", { sessions: Number(cap.value) });
    });
    button(
      r,
      "@@author_review@@: " + (rules.review.join(" → ") || "@@general_2@@"),
      async () => {
        const roles = prompt(
          "@@additional_roles_after_shared_workflow@@: @@up_to_three_separated_by_commas@@. @@blank@@ — @@remove_2@@.",
          rules.review.join(","),
        );
        if (roles !== null)
          await set("review", {
            roles: roles.trim() ? roles.split(",").map((s) => s.trim()) : [],
          });
      },
    );
    const alternate = Object.hasOwn(cover, owner) ? cover[owner] : null;
    const substitution = row(
        "@@substitution@@ · " +
          owner +
          (alternate && alternate[1] > Date.now() / 1000
            ? " → " +
              alternate[0] +
              " @@to_2@@ " +
              new Date(alternate[1] * 1000).toLocaleString()
            : ""),
      ),
      other = document.createElement("select"),
      endDate = document.createElement("input");
    endDate.type = "datetime-local";
    other.add(new Option("@@no@@", ""));
    for (const name of Object.keys(members))
      if (name !== owner) other.add(new Option(name, name));
    substitution.append(other, endDate);
    button(substitution, "@@assign_until@@", () => {
      if (other.value && endDate.value)
        return set("cover", {
          substitute: other.value,
          until: Math.floor(new Date(endDate.value).getTime() / 1000),
        });
    });
    if (alternate)
      button(substitution, "@@cancel_substitution@@", () =>
        set("cover", { substitute: "", until: 0 }),
      );
    if (rules.deny.length) {
      const grants = row("@@temporarily_lift_personal_restriction@@ · " + owner),
        gate = document.createElement("select"),
        end = document.createElement("input");
      for (const g of rules.deny) gate.add(new Option(labels[g], g));
      end.type = "datetime-local";
      grants.append(gate, end);
      button(grants, "@@allow_until@@", () =>
        set("temporary", {
          gate: gate.value,
          until: Math.floor(new Date(end.value).getTime() / 1000),
        }),
      );
      if (rules.until > Date.now() / 1000)
        button(
          grants,
          "@@cancel_2@@: " +
            labels[rules.unlock] +
            " @@to_2@@ " +
            new Date(rules.until * 1000).toLocaleString(),
          () => set("temporary", { gate: "", until: 0 }),
        );
    }
    restrictions("@@personal_restrictions@@ · " + owner, rules.deny, (deny) =>
      apply("personal", { owner, deny }),
    );
    button(r, "@@assign@@", () => apply("assign", { owner, path: group.value }));
  }
}
async function staffProfile(owner) {
  const data = await staff("read", { owner });
  staffPanel("@@profile@@ · " + data.owner);
  const profile = data.profile;
  for (const [key, label] of [
    ["first", "@@name@@"],
    ["last", "@@last_name@@"],
    ["title", "@@job_title@@"],
    ["display", "@@display_name@@"],
    ["department", "@@department@@"],
    ["bio", "@@about_me@@"],
  ]) {
    const input = document.createElement(key === "bio" ? "textarea" : "input");
    input.value = profile[key];
    input.dataset.profile = key;
    input.setAttribute("aria-label", label);
    input.oninput = () => (profile[key] = input.value);
    row(label).append(input);
  }
  const avatar = row("@@avatar@@ · @@public_images_only@@"),
    picture = new Image();
  function refresh() {
    picture.hidden = !profile.avatar;
    if (profile.avatar) picture.src = "/media/" + profile.avatar + "/thumb";
  }
  picture.alt = "@@avatar@@";
  avatar.append(picture);
  refresh();
  button(avatar, "@@select@@", async () => {
    const select = document.createElement("select");
    select.add(new Option("—", ""));
    for (const f of await action("media")) select.add(new Option(f.name, f.id));
    select.value = profile.avatar || "";
    select.onchange = () => {
      profile.avatar = Number(select.value) || null;
      refresh();
    };
    avatar.querySelector("select")?.remove();
    avatar.append(select);
  });
  button(avatar, "@@remove@@", () => {
    profile.avatar = null;
    avatar.querySelector("select")?.remove();
    refresh();
  });
  button(list, "@@save_profile@@", async () => {
    await staff("save", { owner, token: data.token, profile });
    panel.close();
  }).id = "saveProfile";
}
$("#myProfile").onclick = guarded(() => staffProfile());
