#!/usr/bin/env bash
# Downloads the office engines listed in native/engines.pin into native/upstream.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PINS="$ROOT/native/engines.pin"
DEST="$ROOT/native/upstream"
mkdir -p "$DEST"
: > "$DEST/engine-revisions.txt"

while read -r name tag commit _ || [ -n "$name" ]; do
  case "$name" in '' | '#'*) continue ;; esac
  rm -rf "${DEST:?}/$name"
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "$tag" \
    "https://github.com/storytold/$name.git" "$DEST/$name" </dev/null
  actual="$(git -C "$DEST/$name" rev-parse HEAD)"
  if [ "${commit:--}" = "-" ]; then
    echo "::warning::$name $tag is not pinned to a commit. Fetched $actual (record it in native/engines.pin)."
  elif [ "$actual" != "$commit" ]; then
    echo "ERROR: $name $tag is commit $actual, but native/engines.pin expects $commit." >&2
    exit 1
  fi
  echo "$name $tag $actual" | tee -a "$DEST/engine-revisions.txt"
done < "$PINS"

# WordCraft defaults to fonts that are not bundled; use the bundled substitutes.
python3 -I - "$DEST/wordcraft/crates/doc/src/styles.rs" <<'PY'
import sys
from pathlib import Path

path = Path(sys.argv[1])
text = path.read_text(encoding="utf-8")
for old, new in (('= "Aptos";', '= "Carlito";'), ('= "Aptos Display";', '= "Inter";')):
    if old not in text:
        print(f"::warning::Default font {old} not found in {path.name}; the font patch did not apply.")
    text = text.replace(old, new)
path.write_text(text, encoding="utf-8")
PY
