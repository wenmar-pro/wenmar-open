#!/usr/bin/env bash
# Tests scripts/shop-sources.sh with a stand-in for open-data and for gh: it
# fetches nothing and publishes nothing.
set -euo pipefail
cd "$(dirname "$0")/.."

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir -p "$scratch/bin" "$scratch/release"

cat > "$scratch/open-data" <<'EOF'
#!/usr/bin/env bash
# open-data fetch <source> --dir <dir>
echo "$2" >> "$SCRATCH/asked"
mkdir -p "$4/sources/$2"
case " ${DOWN:-} " in *" $2 "*) touch "$4/sources/$2/half.part"; exit 1 ;; esac
echo "{\"source\":\"$2\",\"fetched_at\":\"$(date -u '+%F %T')\"}" > "$4/sources/$2/source.json"
EOF
cat > "$scratch/bin/gh" <<'EOF'
#!/usr/bin/env bash
case "$2" in
download) cp "$SCRATCH/release/$5" "$7/" ;;
view) [ -f "$SCRATCH/release/made" ] ;;
create | upload)
  touch "$SCRATCH/release/made"
  for file in "$@"; do case "$file" in *.tar.gz) cp "$file" "$SCRATCH/release/" ;; esac; done ;;
esac
EOF
chmod +x "$scratch/open-data" "$scratch/bin/gh"
export SCRATCH="$scratch" PATH="$scratch/bin:$PATH" OPEN_DATA_BIN="$scratch/open-data" BUILD_DIR="$scratch/build"

run() {
  rm -rf "$scratch/build" "$scratch/asked"
  scripts/shop-sources.sh fetch > "$scratch/log" 2>&1
}
wrong() {
  echo "shop-sources-test: $*" >&2
  cat "$scratch/log" >&2
  exit 1
}
used="$scratch/build/sources/copies-used.txt"

DOWN=epa-vehicles run && wrong "EPA down and no copy kept: the fetch must fail"

run || wrong "every source answers: the fetch must work"
[ ! -s "$used" ] || wrong "no copy was needed and one is named"
[ "$(wc -l < "$scratch/asked")" = 12 ] || wrong "not all 12 sources were asked"
scripts/shop-sources.sh save > /dev/null
[ -f "$scratch/release/epa-guide.tar.gz" ] || wrong "save kept no copy"

DOWN="epa-vehicles epa-guide epa-emissions" run || wrong "EPA down and copies kept: the fetch must work"
[ "$(wc -l < "$used")" = 3 ] || wrong "the three copies are not each named once"
[ ! -e "$scratch/build/sources/epa-vehicles/half.part" ] || wrong "a half-fetched file was left"
grep -q epa-guide "$scratch/asked" && wrong "a site that is down was asked again"
scripts/shop-sources.sh save | grep -q "nothing newer" || wrong "copies were saved as if new"

DOWN=epa-emissions run || wrong "the last EPA file down: the fetch must work"
[ "$(wc -l < "$used")" = 3 ] || wrong "fetched files and copies were mixed"

DOWN=nhtsa-recalls run && wrong "recalls must never come from a copy"

mkdir "$scratch/old"
echo '{"source":"epa-vehicles","fetched_at":"2020-01-01 00:00:00"}' > "$scratch/old/source.json"
tar -czf "$scratch/release/epa-vehicles.tar.gz" -C "$scratch/old" .
DOWN=epa-vehicles run && wrong "a copy years old must be refused"

echo "shop-sources.sh: every case passed"
