# Walks: a second demo site

[Мхи](../examples/walks.json) is a Russian-language day-trip site. The default installation is unchanged. Check the example from the repository root with:

```sh
cargo build --locked
python3 tests/walks.py
```

The check requires Python with requests. It creates a new directory, generates independent credentials, starts a loopback instance, checks the public pages and submits a fictitious inquiry. It removes its data on exit.

## Interactive tour

Use a fresh shell with no production environment variables, in particular no Terra storage, database or SMTP overrides. From the project root:

```sh
cargo build --locked
binary="$PWD/target/debug/terra-cms"
sandbox=$(mktemp -d)
cp setup.sh "$sandbox/"
cp examples/walks.json "$sandbox/demo.json"
(cd "$sandbox" && sh setup.sh && "$binary" serve --port 40973)
```

Use http://127.0.0.1:40973/ and the generated owner key in the temporary directory for /admin. Stop with Ctrl+C. Remove **only** the temporary directory after the tour. Never re-seed an existing installation. This fixture accepts public submissions and must not be used with real personal data.

1. The homepage combines cards and ordered text blocks. In the editor, reorder a quote and preview it.
2. Open **Прогулки**. Page two shows the forest walk. Open a trip to see its breadcrumb trail and numerically sorted tickets. In the parent editor use **Дочерние страницы** to select trips by title and review batch actions.
3. **Маршрут недели** reuses the bay walk with its own heading and template. The short address /go returns 301 to the catalog. Search for «причала» to find the original.
4. **Запись** submits asynchronously or via native POST without scripts. Review a fictitious submission under **Заявки сайта** and delete it. Optional SMTP alerts are covered in [operations](operations.md); this is not a booking engine.
5. The sitemap and robots endpoints require the configured host. For example: `curl -H 'Host: walks.example' http://127.0.0.1:40973/sitemap.xml`. The noindex search page, mirror and redirect are omitted. Use your own origin and review indexing rules before any deployment.
