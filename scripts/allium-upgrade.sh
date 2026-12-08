#!/usr/bin/env bash
set -euo pipefail

# Keep the allium pin current: find a newer release, and move to it.
#
#   allium-upgrade.sh pinned          the version Cargo.toml pins
#   allium-upgrade.sh latest          the newest version to move to, or nothing
#   allium-upgrade.sh apply <version> move the pin and re-record the fixtures
#
# "Newest" means released on BOTH sides: the `allium-parser` library on
# crates.io and the `allium` CLI as a juxt/allium-tools release. The two must
# move together — the library is what this tool calls, the CLI is what the
# recordings come from and what a reader runs, and tests/agreement.rs asserts
# they say the same thing. A version that exists on one side only prints
# nothing, and the scheduled workflow tries again next week.
#
# `apply` refuses unless the installed CLI is the version asked for, for the
# same reason `the_installed_cli_still_matches_the_recordings` exists: a
# recording stamped with one version and made by another is worse than none.
#
# It does not judge the result. A shape change upstream shows as a diff in the
# recordings or as a failing `just check` on the pull request, and a person
# reads it (CLAUDE.md, stipulation 5).

. "$(dirname "$0")/common.sh"

here="$(cd "$(dirname "$0")/.." && pwd)"
manifest="$here/Cargo.toml"
library="$here/crates/inspect-model/src/library.rs"
# crates.io refuses requests with no User-Agent. Generic on purpose.
agent="allium-inspect-upgrade-check"

pinned() {
    local version
    version="$(sed -n 's/^allium-parser = "=\([0-9][0-9.]*\)"$/\1/p' "$manifest")"
    [ -n "$version" ] || fail "no exact allium-parser pin (allium-parser = \"=X.Y.Z\") in $manifest"
    echo "$version"
}

# Exit 0 when $1 is strictly newer than $2 (dotted numeric versions).
newer() {
    [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -1)" = "$1" ]
}

cli_url() {
    echo "https://github.com/juxt/allium-tools/releases/download/v$1/allium-x86_64-unknown-linux-gnu.tar.gz"
}

latest() {
    local current crate
    current="$(pinned)"
    crate="$(curl -fsS -A "$agent" https://crates.io/api/v1/crates/allium-parser |
        jq -r '.crate.max_stable_version // empty')" ||
        fail "could not read allium-parser from crates.io"
    [ -n "$crate" ] || fail "crates.io returned no stable allium-parser version"
    if ! newer "$crate" "$current"; then
        echo "allium-parser $current is current" >&2
        return 0
    fi
    if ! curl -fsSIL -o /dev/null "$(cli_url "$crate")"; then
        echo "allium-parser $crate is on crates.io but the CLI release v$crate is not; waiting" >&2
        return 0
    fi
    echo "$crate"
}

apply() {
    local version="${1:-}" installed
    case "$version" in
        [0-9]*.[0-9]*.[0-9]*) ;;
        *) fail "apply needs a version like 3.7.2, got '$version'" ;;
    esac
    installed="$(allium --version 2>/dev/null || true)"
    case "$installed" in
        "allium $version "* | "allium $version") ;;
        *) fail "the installed CLI is '${installed:-not installed}', not allium $version — the recordings must come from the version pinned" ;;
    esac
    sed -i.bak "s/^allium-parser = \"=[0-9][0-9.]*\"$/allium-parser = \"=$version\"/" "$manifest"
    rm -f "$manifest.bak"
    [ "$(pinned)" = "$version" ] || fail "the pin in $manifest did not move to $version"
    # allium-parser does not export its version, so inspect-model names it;
    # `the_reported_version_is_the_parser_cargo_resolved` fails if this misses.
    sed -i.bak "s/^pub const ALLIUM_PARSER_VERSION: &str = \"[0-9][0-9.]*\";$/pub const ALLIUM_PARSER_VERSION: \&str = \"$version\";/" "$library"
    rm -f "$library.bak"
    grep -q "^pub const ALLIUM_PARSER_VERSION: &str = \"$version\";$" "$library" ||
        fail "ALLIUM_PARSER_VERSION in $library did not move to $version"
    (cd "$here" && cargo update -p allium-parser --precise "$version")
    bash "$here/scripts/refresh-fixtures.sh"
}

case "${1:-}" in
    pinned) pinned ;;
    latest) latest ;;
    apply) apply "${2:-}" ;;
    url) cli_url "${2:?a version}" ;;
    *) fail "usage: $0 pinned | latest | apply <version> | url <version>" ;;
esac
