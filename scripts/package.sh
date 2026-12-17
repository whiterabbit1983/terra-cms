#!/usr/bin/env bash
# Build a private candidate from an explicit allowlist, not the deployment directory.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release --bin terra-strict --bin terra-operator
TERRA_STRICT_BIN="$PWD/target/release/terra-strict" TERRA_OPERATOR_BIN="$PWD/target/release/terra-operator" cargo build --locked --release --bin terra-cms --features bundle-linux
bin=target/release/terra-cms
version=$(env -i PATH="$PATH" "$bin" --version | cut -d' ' -f2)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+([-][a-z0-9.]+)?$ ]]
name="terra-cms-$version-linux-$(uname -m)"
mkdir -p target/dist
standalone="terra-$version-linux-$(uname -m)"
install -m 755 "$bin" "target/dist/$standalone"
(cd target/dist && sha256sum "$standalone" > "$standalone.sha256" && sha256sum -c "$standalone.sha256")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
out="$tmp/$name"
mkdir -p "$out/deploy"
install -m 755 "$bin" "$out/"
install -m 644 README{,.ru}.md CHANGELOG.md SECURITY.md Cargo.lock demo.json "$out/"
ln "$out/terra-cms" "$out/terra"
"$out/terra" schema page.get --json >/dev/null
# The executable alone must work from an empty directory without any PATH tools.
mkdir "$tmp/isolated"
install -m 755 "$bin" "$tmp/isolated/terra"
(cd "$tmp/isolated" && export PATH=/nonexistent && ./terra new demo --starter business >/dev/null && ./terra validate --directory demo >/dev/null &&
 ./terra release keygen --key test.key >/dev/null &&
 ./terra build --directory demo --site demo --sequence 1 --key test.key --output app >/dev/null)
install -d "$out/examples"
install -m 644 examples/{walks,club,studio}.json "$out/examples/"
install -m 644 deploy/{terra.service,terra-backup.service,terra-backup.timer,terra-snapshot@.service,terra-snapshot@.timer,nginx.conf,terra-immutable@.service,terra-immutable@.socket,immutable.environment,immutable.nginx.conf,immutable.apparmor,immutable-apparmor.conf,immutable-selinux.conf,terra_company.te,terra_company.fc} "$out/deploy/"
while IFS= read -r -d '' f; do
    install -D -m 644 "$f" "$out/$f"
done < <(find docs -type f \( -name '*.md' -o -name '*.json' \) -print0)
(cd "$out" && find . -type f ! -name SHA256SUMS -print0 | LC_ALL=C sort -z | xargs -0 sha256sum > SHA256SUMS)
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@${SOURCE_DATE_EPOCH:-0}" -czf "$tmp/$name.tar.gz" -C "$tmp" "$name"
mv "$tmp/$name.tar.gz" target/dist/
(cd target/dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256" && sha256sum -c "$name.tar.gz.sha256")
