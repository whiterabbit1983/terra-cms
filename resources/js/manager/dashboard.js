async function jobTools(reload) {
  const request = async (data) => JSON.parse(await api("jobs", data));
  const kinds = {
    clear: "@@clear_cache_2@@",
    prune: "@@prune_expired_sessions_and_autosaves@@",
    bindings: "@@check_element_files@@",
  };
  const states = {
    queued: "@@queued@@",
    running: "@@running@@",
    done: "@@done@@",
    failed: "@@error@@",
    cancelled: "@@cancelled@@",
  };
  const periods = {
    0: "@@once@@",
    3600: "@@hourly@@",
    86400: "@@daily@@",
    604800: "@@weekly@@",
  };
  const form = row("@@local_time@@. @@leave_date_blank_to_run_now@@.");
  form.insertAdjacentHTML(
    "beforeend",
    '<select id="jobKind"></select><input type="datetime-local" id="jobStart"><select id="jobPeriod"></select>',
  );
  for (const [k, v] of Object.entries(kinds))
    $("#jobKind").add(new Option(v, k));
  for (const [k, v] of Object.entries(periods))
    $("#jobPeriod").add(new Option(v, k));
  button(form, "@@queue@@", async () => {
    const when = $("#jobStart").value;
    await request({
      action: "schedule",
      kind: $("#jobKind").value,
      due: when ? Math.floor(new Date(when).getTime() / 1000) : 0,
      period: Number($("#jobPeriod").value),
    });
    await reload();
  });
  button(form, "@@refresh@@", reload);
  for(const entry of JSON.parse(await api("deliveries",{action:"summary"})))row("@@delivery@@ · "+states[entry.state]+" · "+entry.count);
  const notices = JSON.parse(await api("deliveries", { action: "list" }));
  if (notices.length) row("@@delivery@@ · @@to_2@@ 100 @@records@@");
  for (const d of notices) {
    const r = row(
      (d.recipient==="@form-mail"?"@@form_email@@":d.recipient+" · @@version@@ "+d.version) +
        (d.state==="queued"?" · "+new Date(d.due*1000).toLocaleString():"") +
        " · " +
        states[d.state] +
        " · @@attempts@@: " +
        d.attempts,
    );
    if (d.state === "failed")
      for (const action of ["retry", "discard"]) {
        button(r, action === "retry" ? "@@retry@@" : "@@delete@@", async () => {
          if (
            action === "discard" &&
            !confirm("@@delete_undelivered_notification@@?")
          )
            return;
          await api("deliveries", { action, id: d.id });
          await reload();
        });
      }
  }
  for (const job of await request({ action: "list" })) {
    const r = row(
      [
        kinds[job.kind],
        states[job.state],
        periods[job.period],
        new Date(
          (job.state === "queued" ? job.due : job.updated) * 1000,
        ).toLocaleString("ru"),
        job.message,
      ]
        .filter(Boolean)
        .join(" · "),
    );
    for (const action of job.state === "failed"
      ? ["retry", "cancel"]
      : job.state === "queued"
        ? ["cancel"]
        : []) {
      button(r, action === "retry" ? "@@retry@@" : "@@cancel_2@@", async () => {
        await request({ action, id: job.id });
        await reload();
      });
    }
  }
}
async function diagnosticsTools(reload) {
  const request = async (data) => JSON.parse(await api("diagnostics", data));
  const entries = await request({ action: "list" });
  const header = row("@@repeated_errors_in_the_same_version_are_gr@@.");
  const input = document.createElement("input");
  input.type = "search";
  input.placeholder = "@@search_by_error@@, @@version_or@@ #ID";
  header.append(input);
  button(header, "@@refresh@@", reload);
  const areas = {
    jobs: "@@jobs@@",
    render: "@@page@@",
    preview: "@@preview@@",
    storage: "@@storage@@",
    elements: "@@file_elements@@",
    packages: "@@extensions@@",
  };
  const format = (ts) => new Date(ts * 1000).toLocaleString("ru");
  for (const event of entries) {
    const r = row(
      (areas[event.area] || event.area) +
        (event.page ? " #" + event.page : "") +
        " · @@version@@ " +
        event.revision +
        " · " +
        event.message +
        " · ×" +
        event.hits +
        " · " +
        format(event.last),
    );
    r.title = "@@first_seen@@: " + format(event.first);
    button(r, "@@resolve_error_2@@", async () => {
      await request({ action: "resolve", id: event.id, hits: event.hits });
      await reload();
    });
  }
  input.oninput = () => {
    for (const r of list.children)
      if (r !== header)
        r.hidden = !r.textContent
          .toLowerCase()
          .includes(input.value.toLowerCase().trim());
  };
  if (!entries.length) row("@@no_recorded_errors@@.");
}
function dashboardRoles() {
  const panel = row("@@staff_dashboards@@ · @@accessible_pages_only@@");
  const select = document.createElement("select");
  select.id = "dashboardRole";
  for (const name of ["editor", "viewer", ...Object.keys(site.policies || {})])
    select.add(new Option(name, name));
  panel.append(select);
  site.dashboards ??= {};
  const choices = new Map();
  for (const [key, title] of [
    ["content", "@@pages@@"],
    ["schedule", "@@upcoming_events@@"],
  ]) {
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    box.value = key;
    label.append(box, title);
    panel.append(label);
    choices.set(key, box);
  }
  select.onchange = () => {
    for (const [key, box] of choices)
      box.checked = site.dashboards[select.value]?.includes(key) || false;
  };
  select.onchange();
  button(panel, "@@apply_to_role@@", () => {
    const selected = [...choices]
      .filter(([, box]) => box.checked)
      .map(([k]) => k);
    if (selected.length) site.dashboards[select.value] = selected;
    else delete site.dashboards[select.value];
    changed();
    statusText("@@save_all_2@@, @@to_update_role_dashboard@@.");
  });
}
async function dashboard(reload) {
  const stats = await action("dashboard");
  const head = row(
    "@@saved_version@@ №" +
      stats.version +
      " · " +
      new Date(stats.now * 1000).toLocaleString("ru"),
  );
  button(head, "@@refresh@@", reload);
  if (role === "admin")
    button(head, "@@configure_roles@@", () => {
      list.replaceChildren();
      dashboardRoles();
      button(list, "@@back@@", reload);
    });
  const toggles = row("@@widgets@@"),
    grid = document.createElement("div");
  grid.id = "summaryGrid";
  list.append(grid);
  let hidden = new Set();
  try {
    hidden = new Set(
      JSON.parse(localStorage.getItem("terra.hiddenWidgets") || "[]"),
    );
  } catch {}
  function widget(key, title, lines) {
    if (stats.widgets && !stats.widgets.includes(key)) return;
    const card = document.createElement("section"),
      heading = document.createElement("strong");
    heading.textContent = title;
    card.append(heading);
    grid.append(card);
    for (const text of lines) {
      const line = document.createElement("div");
      line.textContent = text;
      card.append(line);
    }
    const label = document.createElement("label"),
      box = document.createElement("input");
    box.type = "checkbox";
    card.hidden = hidden.has(key);
    box.checked = !card.hidden;
    label.append(box, title);
    toggles.append(label);
    box.onchange = () => {
      card.hidden = !box.checked;
      if (card.hidden) hidden.add(key);
      else hidden.delete(key);
      try {
        localStorage.setItem(
          "terra.hiddenWidgets",
          JSON.stringify([...hidden]),
        );
      } catch {}
    };
  }
  const { active, published, total } = stats.content;
  const schedule = (stats.content.schedule || []).map(
    ([ts, start, id, title]) => ({
      ts,
      text: (start ? "@@start@@" : "@@end@@") + " · #" + id + " " + title,
    }),
  );
  widget("content", "@@pages@@", [
    "@@outside_trash@@: " + active,
    "@@marked_published@@: " + published,
    "@@drafts@@: " + (active - published),
    "@@in_trash@@: " + (total - active),
  ]);
  widget(
    "schedule",
    "@@upcoming_events@@",
    schedule.length
      ? schedule
          .sort((a, b) => a.ts - b.ts)
          .slice(0, 5)
          .map(
            (e) => new Date(e.ts * 1000).toLocaleString("ru") + " · " + e.text,
          )
      : ["@@no_scheduled_publications@@"],
  );
  if (stats.widgets) return;
  for (const card of stats.extensions || [])
    widget("extension:" + card.name, "@@extension@@ · " + card.name, card.lines);
  widget("users", "@@accounts@@", [
    "@@staff@@: " + stats.accounts,
    "@@visitors@@: " + stats.visitors,
    "@@applications_2@@: " + stats.pending,
  ]);
  widget("assets", "@@files_and_packages@@", [
    "@@images_2@@: " + stats.images,
    "@@protected_files@@: " + stats.downloads,
    "@@active_packages@@: " + stats.enabled + " @@of@@ " + stats.packages,
  ]);
  widget("traffic", "@@pages_since_startup@@", [
    "@@requests@@: " + stats.requests,
    "@@cache_hits@@: " + stats.hits,
    "@@not_found@@: " + stats.missing,
    "@@server_errors@@: " + stats.errors,
    "@@cached@@: " +
      stats.cache_pages +
      " · " +
      Math.ceil(stats.cache_bytes / 1024) +
      " @@kb@@",
  ]);
  widget(
    "history",
    "@@recent_versions@@",
    stats.history.map(
      (h) => "№" + h.version + " · " + h.author + " · " + h.created,
    ),
  );
}
