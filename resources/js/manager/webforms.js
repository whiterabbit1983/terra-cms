async function commentTools(offset = 0, published = false) {
  const entries = JSON.parse(
    await api("comments", { action: "list", offset, public: published }),
  );
  list.replaceChildren();
  const header = row(published ? "@@published_5@@" : "@@pending_review@@");
  button(header, published ? "@@pending_3@@" : "@@published_4@@", () =>
    commentTools(0, !published),
  );
  if (offset)
    button(header, "@@back@@", () => commentTools(offset - 25, published));
  if (entries.length === 25)
    button(header, "@@next@@", () => commentTools(offset + 25, published));
  if (!entries.length) row("@@no_comments@@");
  for (const e of entries) {
    const line = row(
      "#" +
        e.page +
        " · " +
        e.author +
        " · " +
        new Date(e.created * 1000).toLocaleString(),
    );
    const body = document.createElement("p");
    body.textContent = e.body;
    body.style.whiteSpace = "pre-wrap";
    line.append(body);
    async function apply(action) {
      await api("comments", { action, id: e.id });
      await commentTools(offset, published);
    }
    if (!published) button(line, "@@publish@@", () => apply("approve"));
    button(line, "@@delete@@", () => {
      if (confirm("@@delete_comment@@?")) return apply("delete");
    });
  }
}
async function inboxTools(offset = 0, form = "", unread = false) {
  const result = JSON.parse(
    await api("inbox", { action: "list", offset, form, unread }),
  );
  list.replaceChildren();
  const search = row("@@applications_2@@ · " + (offset + 1));
  search.insertAdjacentHTML(
    "beforeend",
    '<input placeholder="@@form_key@@"><label><input type="checkbox"> @@new@@</label>',
  );
  const [name, fresh] = search.querySelectorAll("input");
  name.value = form;
  fresh.checked = unread;
  button(search, "@@find@@", () =>
    inboxTools(0, name.value.trim(), fresh.checked),
  );
  button(search, "JSON · @@current_page@@", async () => {
    const data = JSON.parse(
      await api("inbox", { action: "export", offset, form, unread }),
    );
    const link = document.createElement("a");
    link.download = "inbox-" + offset + ".json";
    link.href = URL.createObjectURL(
      new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }),
    );
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 30000);
  }).id = "exportInbox";
  if (offset)
    button(search, "@@back@@", () => inboxTools(offset - 25, form, unread));
  if (result.more)
    button(search, "@@next@@", () => inboxTools(offset + 25, form, unread));
  if (!result.entries.length) row("@@no_entries@@");
  for (const e of result.entries) {
    const line = row(
      (e.state === "new" ? "● " : "") +
        e.form +
        " · " +
        new Date(e.created * 1000).toLocaleString() +
        " · " +
        e.id,
    );
    button(line, "@@read_4@@", async () => {
      const data = JSON.parse(await api("inbox", { action: "read", id: e.id }));
      const text = document.createElement("pre");
      text.style.whiteSpace = "pre-wrap";
      text.style.overflowWrap = "anywhere";
      text.textContent = Object.entries(data.values)
        .map(([k, v]) => k + ": " + v)
        .join("\n");
      line.querySelector("span").textContent = line
        .querySelector("span")
        .textContent.replace(/^● /, "");
      line.querySelector("pre")?.remove();
      line.append(text);
      if (data.attachment) {
        const [ext, encoded] = data.attachment.split(":");
        button(text, "@@download_attachment@@ · " + ext, () => {
          const link = document.createElement("a");
          link.download = e.id + "." + ext;
          link.href = URL.createObjectURL(
            new Blob([Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0))], {
              type: "application/octet-stream",
            }),
          );
          link.click();
          setTimeout(() => URL.revokeObjectURL(link.href), 30000);
        });
      }
    });
    button(line, "@@delete@@", async () => {
      if (confirm("@@delete_submission_permanently@@?")) {
        await api("inbox", { action: "delete", id: e.id });
        await inboxTools(offset, form, unread);
      }
    });
  }
}
function webformTools(reload) {
  const forms = (site.webforms ??= {});
  const header = row(
    "@@public_form@@. @@any_visitor_may_submit_an_enabled_form@@. @@never_request_passwords@@.",
  );
  header.insertAdjacentHTML(
    "beforeend",
    '<input id="webName" placeholder="@@key_2@@, @@for_example@@ contact"><input id="webTitle" placeholder="@@title@@"><input id="webMessage" value="@@thank_you_for_contacting_us@@!"><label><input id="webEnabled" type="checkbox"> @@accept_submissions@@</label><label><input id="webAttachment" type="checkbox"> @@attachment_up_to@@ 96 @@kb@@</label><input type="number" id="webDays" min="1" max="36500" placeholder="@@retention_days@@ (@@empty@@: @@indefinitely@@)"><input id="webSteps" placeholder="trim,verified,notice,audit,email" title="@@blank@@: email. @@disable@@: -">',
  );
  const fields = document.createElement("div");
  list.append(fields);
  function add(f = {}) {
    const line = document.createElement("div");
    line.className = "row";
    line.innerHTML =
      '<input placeholder="@@key_2@@"><input placeholder="@@caption@@"><select><option value="text">@@row@@</option><option value="email">@@e@@. @@mail@@</option><option value="tel">@@phone@@</option><option value="textarea">@@text@@</option><option value="select">@@list@@</option><option value="number">@@number@@</option><option value="time">@@time@@</option><option value="date">@@date@@</option><option value="checkbox">@@checkbox@@</option></select><label><input type="checkbox"> @@required@@</label>';
    fields.append(line);
    const [key, label, required] = line.querySelectorAll("input"),
      kind = line.querySelector("select");
    key.value = f.key || "";
    label.value = f.label || "";
    kind.value = f.kind || "text";
    required.checked = !!f.required;
    const choices = document.createElement("textarea");
    choices.placeholder = "@@one_option_per_line@@";
    choices.value = (f.options || []).join("\n");
    line.append(choices);
    kind.onchange = () => (choices.hidden = kind.value !== "select");
    kind.onchange();
    button(line, "↑", () => {
      if (line.previousElementSibling)
        fields.insertBefore(line, line.previousElementSibling);
    });
    button(line, "×", () => line.remove());
    const dependency = document.createElement("input"),
      expected = document.createElement("input");
    dependency.placeholder = "@@depends_on_key@@";
    expected.placeholder = "@@equals@@";
    dependency.value = f.when?.[0] || "";
    expected.value = f.when?.[1] || "";
    line.append(dependency, expected);
    line.value = () => ({
      ...(dependency.value ? { when: [dependency.value, expected.value] } : {}),
      key: key.value.trim(),
      label: label.value.trim(),
      kind: kind.value,
      required: required.checked,
      ...(kind.value === "select"
        ? { options: choices.value.split(/\r?\n/) }
        : {}),
    });
  }
  add({
    key: "email",
    label: "@@email@@",
    kind: "email",
    required: true,
  });
  const options = row("@@up_to_2@@ 16 @@fields_2@@. @@keys@@: @@latin_letters_2@@, @@digits@@, @@hyphen@@.");
  button(options, "@@add_field@@", () => add());
  button(options, "@@apply@@", () => {
    const key = $("#webName").value.trim();
    if (!/^[a-zA-Z0-9-]{1,48}$/.test(key) || key in Object.prototype)
      throw Error("@@check_form_key@@");
    forms[key] = {
      title: $("#webTitle").value.trim(),
      message: $("#webMessage").value.trim(),
      enabled: $("#webEnabled").checked,
      attachment: $("#webAttachment").checked,
      ...($("#webSteps").value.trim()
        ? {
            handlers:
              $("#webSteps").value.trim() === "-"
                ? []
                : $("#webSteps")
                    .value.split(",")
                    .map((k) => k.trim()),
          }
        : {}),
      ...($("#webDays").value
        ? { retention_days: $("#webDays").valueAsNumber }
        : {}),
      fields: [...fields.children].map((r) => r.value()),
    };
    changed();
    reload();
  }).id = "applyWebForm";
  for (const [name, form] of Object.entries(forms)) {
    const r = row(
      form.title +
        " · [[Form? &name=`" +
        name +
        "`]] · " +
        (form.enabled ? "@@accepting_submissions@@" : "@@disabled_3@@"),
    );
    button(r, "@@edit_2@@", () => {
      $("#webName").value = name;
      $("#webTitle").value = form.title;
      $("#webMessage").value = form.message;
      $("#webEnabled").checked = form.enabled;
      $("#webAttachment").checked = !!form.attachment;
      $("#webSteps").value = form.handlers
        ? form.handlers.join(",") || "-"
        : "";
      $("#webDays").value = form.retention_days || "";
      fields.replaceChildren();
      form.fields.forEach(add);
    });
    button(r, "@@delete@@", () => {
      if (confirm("@@delete_form_definition@@? @@submissions_will_remain@@.")) {
        delete forms[name];
        changed();
        reload();
      }
    });
  }
}
