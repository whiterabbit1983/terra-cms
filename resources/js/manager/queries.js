function listingTag(values) {
  const args = { ...values };
  if (!args.tpl || !args.parent) throw Error("@@section_and_chunk_required@@");
  for (const [key, max] of [
    ["depth", 32],
    ["limit", 100],
  ])
    if (!/^[1-9]\d*$/.test(args[key]) || Number(args[key]) > max)
      throw Error("@@check_2@@ " + key);
  const sort = [args.sort];
  for (let i = 2; i <= 4; i++) {
    if (args["sort" + i]) sort.push(args["sort" + i]);
    delete args["sort" + i];
  }
  if (sort.length > 1 && sort[0] === "tree")
    throw Error("@@choose_primary_sort_field@@");
  if (args.sort) args.sort = sort.join(",");
  if (args.groupTpl && !args.group) throw Error("@@choose_grouping_field@@");
  if (args.similar && args.similar.split(",").length > 4)
    throw Error("@@up_to_four_fields@@");
  if (!args.relation) delete args.direction;
  if (!args.field) delete args.equals;
  if (!args.paginate) {
    delete args.radius;
    delete args.arrows;
  }
  const parts = [];
  for (const [key, value] of Object.entries(args)) {
    if (!value && key !== "equals") continue;
    if (/\x60|\[\[|\]\]|[\r\n]/.test(value))
      throw Error("@@invalid_separator@@");
    parts.push("&" + key + "=`" + value + "`");
  }
  return (
    "[[" +
    (args.filters ? "Catalog" : "Resources") +
    "? " +
    parts.join(" ") +
    "]]"
  );
}
function queryBuilder() {
  workspacePanel("@@query_builder@@");
  const controls = new Map(),
    fields = Object.keys(site.variables || {}),
    chunks = Object.keys(site.chunks);
  const select = (key, label, options, optional = true) => {
    const el = document.createElement("select");
    if (optional) el.add(new Option("—", ""));
    for (const opt of options)
      el.add(
        Array.isArray(opt) ? new Option(opt[1], opt[0]) : new Option(opt, opt),
      );
    return add(key, label, el);
  };
  function add(key, label, el) {
    el.id = "query-" + key;
    el.setAttribute("aria-label", label);
    controls.set(key, el);
    row(label).append(el);
    return el;
  }
  const pages = site.pages.filter((p) => !p.deleted && !p.restricted);
  select(
    "parent",
    "@@container@@",
    pages.map((p) => [p.id, "#" + p.id + " · " + p.title]),
    false,
  );
  select("tpl", "@@row_chunk@@", chunks, false);
  select("template", "@@template@@", Object.keys(site.templates));
  select("model", "@@model@@", Object.keys(site.models || {}));
  select("isfolder", "@@type@@", [
    ["1", "@@sections_2@@"],
    ["0", "@@documents_2@@"],
  ]);
  for (const [key, label, max, initial] of [
    ["depth", "@@depth@@", 32, 1],
    ["limit", "@@per_page@@", 100, 10],
  ]) {
    const el = add(key, label, document.createElement("input"));
    el.type = "number";
    el.min = 1;
    el.max = max;
    el.value = initial;
  }
  select(
    "relation",
    "@@resource_relation@@",
    fields.filter((k) => site.variables[k].kind === "resource"),
  );
  select(
    "direction",
    "@@direction@@",
    [
      ["out", "@@from_current_page@@"],
      ["in", "@@to_current_page@@"],
    ],
    false,
  );
  select("field", "@@comparison_field@@", fields);
  add("equals", "@@equals@@", document.createElement("input"));
  const sortKeys = [
    "title",
    "id",
    "slug",
    ...fields
      .filter((k) =>
        [
          "text",
          "number",
          "date",
          "time",
          "select",
          "radio",
          "checkbox",
          "multiselect",
        ].includes(site.variables[k].kind),
      )
      .map((k) => "tv." + k),
  ];
  const similar = select(
    "similar",
    "@@similarity@@ · @@up_to_four@@ TV",
    sortKeys.filter((k) => k.startsWith("tv.")).map((k) => k.slice(3)),
    false,
  );
  similar.multiple = true;
  similar.selectedIndex = -1;
  const choices = sortKeys.flatMap((k) => [k, "-" + k]);
  select("sort", "@@sort_by@@", ["tree", ...choices], false);
  for (let i = 2; i <= 4; i++) select("sort" + i, "@@then_by@@ " + i, choices);
  select("order", "@@order@@", ["asc", "desc"], false);
  select(
    "group",
    "@@group_by@@ TV",
    sortKeys.filter((k) => k.startsWith("tv.")).map((k) => k.slice(3)),
  );
  select("groupTpl", "@@group_heading_chunk@@", chunks);
  const include = select("include", "@@output@@ TV · @@to_2@@ 16", fields, false);
  include.multiple = true;
  include.selectedIndex = -1;
  select("paginate", "@@pagination@@", [["1", "@@enable@@"]]);
  select("radius", "@@adjacent_numbers@@", ["1", "2", "3", "4", "5", "6"]);
  select("arrows", "@@previous_and_next@@", [["1", "@@display@@"]]);
  const filter = select(
    "filters",
    "@@catalog_filters@@ · @@to_2@@ 4 @@lists_and@@ 1 @@numbers@@",
    fields.filter((k) =>
      ["number", "select", "radio", "multiselect"].includes(
        site.variables[k].kind,
      ),
    ),
    false,
  );
  filter.multiple = true;
  filter.selectedIndex = -1;
  const result = document.createElement("textarea");
  result.id = "queryResult";
  result.readOnly = true;
  function build() {
    result.value = "";
    const args = Object.fromEntries(
      [...controls].map(([key, el]) => [
        key,
        el.multiple
          ? [...el.selectedOptions].map((o) => o.value).join(",")
          : el.value,
      ]),
    );
    if (include.selectedOptions.length > 16) throw Error("@@up_to_2@@ 16 TV");
    const selected = [...filter.selectedOptions],
      numbers = selected.filter(
        (o) => site.variables[o.value].kind === "number",
      ).length;
    if (numbers > 1 || selected.length - numbers > 4)
      throw Error("@@up_to_four_lists_and_one_number@@");
    if (args.radius === "") delete args.radius;
    result.value = listingTag(args);
    return result.value;
  }
  const bar = row("@@copy_the_tag_into_a_template_or_chunk@@");
  button(bar, "@@generate@@", () => {
    build();
    result.select();
  }).id = "buildListing";
  list.append(result);
  const preview = document.createElement("div");
  let generation = 0;
  button(bar, "@@preview@@", async () => {
    const tag = build(),
      copy = structuredClone(site),
      p = copy.pages.find((q) => q.id === Number(controls.get("parent").value));
    if (
      !p ||
      copy.element_files?.["templates:" + p.template] ||
      !["default", "html"].includes(p.format || "default") ||
      (p.resource?.type || "document") !== "document"
    )
      throw Error("@@to_preview_select@@ HTML-@@a_section_with_a_stored_template@@");
    copy.templates[p.template] = tag;
    const request = ++generation;
    const html = await api("preview", { site: copy, id: p.id });
    if (
      preview.isConnected &&
      panel.open &&
      request === generation &&
      result.value === tag
    ) {
      const frame = document.createElement("iframe");
      frame.title = "@@query_preview@@";
      frame.setAttribute("sandbox", "");
      frame.srcdoc = html;
      preview.replaceChildren(frame);
    }
  }).id = "previewListing";
  list.append(preview);
  for (const el of controls.values())
    el.oninput = () => {
      result.value = "";
      generation++;
      preview.replaceChildren();
    };
}
