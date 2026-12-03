#!/usr/bin/env bash
# Prove committed dist matches source: consumers install it from git with no build step.
set -euo pipefail
export LC_ALL=C
if [ "$#" -ne 0 ]; then
    echo 'usage: ui-dist-check.sh' >&2
    exit 2
fi
cd "$(dirname "$0")/.."
if ! status=$(git status --porcelain --untracked-files=all --ignored -- ui/dist 2>&1) || [ -n "$status" ]; then
    echo 'ui-dist-check: ui/dist has uncommitted, untracked or ignored files; commit ui/dist as built' >&2
    printf '%s\n' "$status" >&2
    exit 1
fi
invalid_modes=$(git ls-files -s -- ui/dist | awk '$1 != "100644" { sub(/^[^\t]*\t/, ""); print }')
if [ -n "$invalid_modes" ]; then
    echo 'ui-dist-check: ui/dist must hold only regular, non-executable files' >&2
    printf '%s\n' "$invalid_modes" >&2
    exit 1
fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if ! pnpm -C ui exec tsc -p tsconfig.build.json --outDir "$tmp/dist"; then
    echo 'ui-dist-check: the build failed' >&2
    exit 1
fi
if [ ! -d ui/dist ]; then
    echo 'ui-dist-check: ui/dist is missing; run pnpm -C ui build and commit ui/dist' >&2
    exit 1
fi
if ! diff -rq ui/dist "$tmp/dist" >&2; then
    echo 'ui-dist-check: ui/dist does not match a fresh build; run pnpm -C ui build and commit ui/dist' >&2
    exit 1
fi
echo 'ui-dist-check: ui/dist matches a fresh build'
