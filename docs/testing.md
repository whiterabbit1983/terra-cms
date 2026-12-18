# Test Terra CMS 1.2.0-beta.1 locally

[Русский](testing.ru.md) · [Runtime guide](immutable.md) · [Scope](immutable-scope.md)

Use a separate trial folder with invented data. These commands are for Bash on Linux x86_64. Start at the repository root with the prebuilt binary below. If you unpacked the archive instead, use `TERRA="$PWD/terra"` in its top directory. Do not copy a live database, keys or environment file. No AI client, compiler or database server is needed.

## Create a working copy

```bash
TERRA="$PWD/target/dist/terra-1.2.0-beta.1-linux-x86_64"
"$TERRA" --version
umask 077
TRIAL="$(mktemp -d "$HOME/terra-trial.XXXXXXXX")" && cd "$TRIAL" || exit 1
pwd
"$TERRA" new company --starter business --language ru
"$TERRA" new store --starter shop --language ru
"$TERRA" new journal --starter portal --language ru
"$TERRA" new club --starter members --language ru
"$TERRA" dev --directory company --editor --port 8080
```

Keep this terminal open. Save the folder path printed by `pwd`. Open [the site](http://127.0.0.1:8080/) and the entire `Private editor` URL including its secret fragment. Do not share that URL. Change the text in `pages/index.md`, preview and save. Check the refreshed page. Try restoring a previous version in History. Stop with `Ctrl+C` before the next command.

```bash
"$TERRA" status --directory company
"$TERRA" validate --directory company
"$TERRA" dev --directory store --editor --port 8080
```

Open [the storefront](http://127.0.0.1:8080/shop). Edit a price in `inventory.json`, save, then refresh. Prices are in minor currency units. Development cannot place orders or administer real accounts. Stop with `Ctrl+C`.

## Build and run the shop

Continue in the same terminal in the trial folder. Keep the signing key outside the source and service folders. Generate a different operator credential. Neither file belongs in Git.

```bash
mkdir store-service
"$TERRA" release credential --output store-office.key
"$TERRA" release keygen --key store-sign.key
```

Copy the 64 characters of `verify_key` from the last command, not the credential digest. Run this line alone, paste the value without quotes and press Enter.

```bash
read -r PIN
```

Build, verify and start a local Operator with its own SQLite database. This is a local rehearsal, not an isolated service installation. Do not expose these HTTP ports to a network.

```bash
build_store() {
  "$TERRA" build --directory store --profile operator --site store \
    --sequence "$1" --key store-sign.key --output "store-service/app-$1"
}
run_store() {
  "$TERRA" release verify --app "store-service/app-$1" --site store --verify-key "$PIN" &&
  TERRA_SITE_ID=store TERRA_PROFILE=operator TERRA_VERIFY_KEY="$PIN" \
    TERRA_PORT=8081 TERRA_STATE_URL="sqlite://$PWD/store-service/inbox.sqlite?mode=rwc" \
    TERRA_OFFICE_TOKEN="$(<store-office.key)" "./store-service/app-$1"
}
build_store 1 && run_store 1
```

Place a test order at [the running shop](http://127.0.0.1:8081/shop). At [Office](http://127.0.0.1:8081/office) enter the contents of `store-office.key` from a private editor, choose Orders, load the list and accept the order. Check Inventory. There is no payment provider in this example. The path `/admin` must return 404.

## Verify an update and rollback

Stop the shop with `Ctrl+C`. Change the text below the second separator in `store/pages/index.md`. Start a new signed build in the same terminal.

```bash
"$TERRA" validate --directory store && build_store 2 && run_store 2
```

Check the new home page and the existing order. Stop the process, then run `run_store 1`. The old page must return and the order must still exist. Stop again. This example uses identical schemas. Do not apply this shortcut to real deployments; use reviewed slots and backups.

## Other checks

- For `journal`, use a separate signing key, operator token, site ID, service folder and database. In Operator create a published `news` record in Office → Records. Only `title` and `summary` should appear on the home page; `internal` is private.

- For `club`, use another separate Operator setup. Create an invitation in Office, register at `/account` and keep the one-time access key. Member sessions require a dedicated HTTPS origin for reliable secure cookies. Test private files separately from moderated gallery images.

- For the original mutable CMS with `/admin`, use a different empty installation following the [installation guide](guide/release.md). Do not run `init` inside a source project or a production service folder.

Report the version, starter, browser, exact steps and expected versus actual result. Remove credentials, private URLs, cookies and personal data from screenshots and logs. Stopping a process does not remove your trial files.
