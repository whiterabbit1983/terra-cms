# Pottery studio showcase

[examples/studio.json](../examples/studio.json) is a separate Russian-language
demo for a fictional pottery studio. It does not replace the default demo.
Use only in a new, empty installation. The visitor form is a demonstration,
not a reservation service. Do not submit real contact details.

## Try it locally

Build in the checkout, then use a **new temporary directory**. Start from a
clean shell without production environment variables, database URLs, webhook
configuration or SMTP settings.

```sh
cargo build --locked
bin="$PWD/target/debug/terra-cms"
work="$(mktemp -d)"
cp setup.sh "$work/"
cp examples/studio.json "$work/demo.json"
cd "$work"
sh setup.sh
"$bin" serve --port 40973
```

Open <http://127.0.0.1:40973/>. Open the manager at /admin with the owner
key generated inside this temporary installation. Stop it with Ctrl+C.
Never replace a live database or seed file to install this example.

## Explore the site

| Route | Feature |
| --- | --- |
| / | Original pottery illustration, editable introduction, linked booking invitation and course cards |
| /classes | Nested container, columns and a resource listing with prices |
| /classes/cup | Custom lesson section for hand building |
| /classes/wheel | Custom lesson section for throwing |
| /studio | Responsive quotation and studio information |
| /booking | Sample inquiry form with email and text controls |

The story field is a blocks TV. Open the homepage, change alignment or padding
on the introduction and preview the layout. Use the library to insert a linked
invitation or detach a copy. Editing a named shared set and saving the entire
workspace updates all linked placements. The root sets the language; child
pages inherit it to keep navigation and listings in one context.

## Reproduce the checks

After building the debug executable, use Firefox and the Puppeteer Core setup
in [the browser test guide](review-135.md). Run from the repository root:

```sh
node tests/content.cjs
python3 tests/browser.py --builder
python3 tests/browser.py
python3 tests/studio.py
```

The studio test copies the seed into a temporary installation and **removes
the homepage composition**. It recreates the section, heading, paragraph,
background, padding, alignment and library link through the manager controls
in Firefox. The test compares the resulting structured data with the supplied
example, saves it, restarts the server and checks all six public pages. The
templates, custom schemas and remaining pages are supplied by the fixture.
