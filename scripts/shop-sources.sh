#!/usr/bin/env bash
# Fetches every source of the shop file, for .github/workflows/shop-data-release.yml.
#
#   scripts/shop-sources.sh fetch   fetch every source into data/build/sources
#   scripts/shop-sources.sh save    keep a copy of EPA's files for a later run
#
# EPA's site (fueleconomy.gov) has answered GitHub's machines 503 for weeks at
# a time, and its files change a few times a year. So `fetch` uses the copy the
# last good release kept when EPA does not answer, and recalls and bulletins
# are not held up by it. Every other source must answer: those are what the
# weekly release is for.
#
# The copies are the assets of one GitHub release, tagged `source-copies`. Each
# is a source's directory as it was fetched, source.json included, so the shop
# file still says the day the data is from. A copy fetched more than
# MAX_COPY_DAYS ago (default 120) is refused: by then a person should look.
#
# The first copies are made by hand, from a machine EPA answers:
#   for s in epa-vehicles epa-guide epa-emissions; do
#     cargo run --release -p open-data -- fetch $s
#   done
#   scripts/shop-sources.sh save
#
# Environment: OPEN_DATA_BIN, BUILD_DIR, MAX_COPY_DAYS, and what gh needs.
# scripts/shop-sources-test.sh tests this script; run it after changing it.
set -euo pipefail
cd "$(dirname "$0")/.."

OPEN_DATA_BIN=${OPEN_DATA_BIN:-./target/release/open-data}
BUILD_DIR=${BUILD_DIR:-data/build}
MAX_COPY_DAYS=${MAX_COPY_DAYS:-120}
TAG="source-copies"
SOURCES="nhtsa-recalls tc-recalls nhtsa-investigations nhtsa-recall-reports nhtsa-ratings nhtsa-vin-guides epa-vehicles epa-guide epa-emissions nrcan-fuel nhtsa-mfr-comms nhtsa-complaints"
# These go together: the guide and the emissions are matched to the vehicles.
COPIED="epa-vehicles epa-guide epa-emissions"
# Which sources of this fetch are copies, one to a line.
used="$BUILD_DIR/sources/copies-used.txt"

fail() {
  echo "shop-sources: $*" >&2
  exit 1
}

use_copy() {
  local source=$1 directory="$BUILD_DIR/sources/$1" scratch fetched days
  scratch=$(mktemp -d)
  gh release download "$TAG" --pattern "$source.tar.gz" --dir "$scratch" ||
    fail "$source could not be fetched, and the release $TAG has no copy of it"
  # A fetch that failed half way leaves files behind.
  rm -rf "$directory"
  mkdir -p "$directory"
  tar -xzf "$scratch/$source.tar.gz" -C "$directory"
  rm -rf "$scratch"
  [ "$(jq -r .source "$directory/source.json")" = "$source" ] ||
    fail "the copy of $source is not one: its source.json names another source"
  fetched=$(jq -r .fetched_at "$directory/source.json")
  days=$((($(date -u +%s) - $(date -u -d "$fetched" +%s)) / 86400))
  [ "$days" -le "$MAX_COPY_DAYS" ] ||
    fail "the copy of $source was fetched $days days ago; the most is $MAX_COPY_DAYS"
  echo "$source: fetched $fetched UTC" >> "$used"
  echo "::warning::$source did not answer; using the copy fetched $fetched UTC"
}

case "${1:-}" in
fetch)
  mkdir -p "$BUILD_DIR/sources"
  : > "$used"
  for source in $SOURCES; do
    case " $COPIED " in
    *" $source "*)
      # One copy means copies of all three, so they are from one time, and a
      # site that is down is not waited out three times over.
      if [ -s "$used" ] || ! "$OPEN_DATA_BIN" fetch "$source" --dir "$BUILD_DIR"; then
        for copied in $COPIED; do
          grep -q "^$copied:" "$used" || use_copy "$copied"
        done
      fi
      ;;
    *) "$OPEN_DATA_BIN" fetch "$source" --dir "$BUILD_DIR" ;;
    esac
    cat "$BUILD_DIR/sources/$source/source.json"
  done
  ;;
save)
  if [ -s "$used" ]; then
    echo "This run used copies, so there is nothing newer to keep."
    exit 0
  fi
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  files=()
  for source in $COPIED; do
    [ -f "$BUILD_DIR/sources/$source/source.json" ] || fail "$source has not been fetched"
    tar -czf "$scratch/$source.tar.gz" -C "$BUILD_DIR/sources/$source" .
    files+=("$scratch/$source.tar.gz")
  done
  if gh release view "$TAG" > /dev/null 2>&1; then
    gh release upload "$TAG" "${files[@]}" --clobber
  else
    gh release create "$TAG" "${files[@]}" --target main --latest=false \
      --title "Source copies" \
      --notes "EPA's public-domain files as last fetched, for a shop data release to use when EPA's site does not answer. Kept by scripts/shop-sources.sh. Not something to download: see the newest shop data release."
  fi
  ;;
*) fail "say fetch or save" ;;
esac
