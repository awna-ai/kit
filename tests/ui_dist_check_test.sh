#!/usr/bin/env bash
set -u -o pipefail
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0
number=0

new_case() {
    number=$((number + 1))
    repo="$tmp/case-$number"
    mkdir -p "$repo/scripts" "$repo/ui/dist/sub" "$repo/fresh/sub" "$repo/bin"
    if [ -f "$root/scripts/ui-dist-check.sh" ]; then
        cp "$root/scripts/ui-dist-check.sh" "$repo/scripts/"
    fi
    printf 'export const value = 1;\n' > "$repo/fresh/index.js"
    printf 'export declare const value = 1;\n' > "$repo/fresh/sub/index.d.ts"
    cp -R "$repo/fresh/." "$repo/ui/dist/"
    cat > "$repo/bin/pnpm" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$@" >> "$PNPM_LOG"
if [ "$#" -ne 8 ] || [ "$1" != -C ] || [ "$2" != ui ] || [ "$3" != exec ] ||
    [ "$4" != tsc ] || [ "$5" != -p ] || [ "$6" != tsconfig.build.json ] || [ "$7" != --outDir ]; then
    echo 'stub: unexpected build arguments' >&2
    exit 99
fi
case "$8" in
    /*/dist) ;;
    *) echo 'stub: output is not in scratch directory' >&2; exit 99 ;;
esac
scratch=${8%/dist}
if [ ! -d "$scratch" ] || [ "$scratch" = "$PWD/ui" ]; then
    echo 'stub: output is not in scratch directory' >&2
    exit 99
fi
case "$scratch" in
    "$PWD"|"$PWD"/*) echo 'stub: output is not in scratch directory' >&2; exit 99 ;;
esac
printf '%s\n' "$scratch" > "$SCRATCH_LOG"
mkdir -p "$8"
cp -R "$FRESH/." "$8/"
exit "${PNPM_STATUS:-0}"
STUB
    chmod +x "$repo/bin/pnpm"
    git init -q "$repo"
    commit_fixture
    build_expected=1
    unset PNPM_STATUS
    export PNPM_LOG="$repo/pnpm-args" FRESH="$repo/fresh" SCRATCH_LOG="$repo/scratch-path"
}

commit_fixture() {
    git -C "$repo" add -A
    git -C "$repo" -c user.name=Test -c user.email=test@example.invalid -c commit.gpgsign=false commit -qm 'Record a fixture.'
}

expect() {
    local name=$1 expected=$2 wanted=$3 actual
    shift 3
    # Invoke from outside the fixture to prove location independence.
    PATH="$repo/bin:$PATH" bash "$repo/scripts/ui-dist-check.sh" "$@" \
        > "$repo/stdout" 2> "$repo/stderr"
    actual=$?
    if [ "$actual" -ne "$expected" ]; then
        printf 'ui_dist_check_test: FAIL %s: expected exit %s, got %s\n' "$name" "$expected" "$actual"
        failed=1
    fi
    local diagnostic="$repo/stderr"
    if [ "$expected" -eq 0 ]; then diagnostic="$repo/stdout"; fi
    if ! grep -F -q -- "$wanted" "$diagnostic"; then
        printf 'ui_dist_check_test: FAIL %s: expected diagnostic absent: %s\n' "$name" "$wanted"
        failed=1
    fi
    if [ "$expected" -ne 0 ] && grep -F -q 'matches a fresh build' "$repo/stdout" "$repo/stderr"; then
        printf 'ui_dist_check_test: FAIL %s: success diagnostic on failure\n' "$name"
        failed=1
    fi
    if [ "$build_expected" -eq 1 ]; then
        if [ ! -f "$PNPM_LOG" ] || [ "$(wc -l < "$PNPM_LOG")" -ne 8 ] ||
            [ "$(sed -n '1,7p' "$PNPM_LOG")" != "$(printf '%s\n' -C ui exec tsc -p tsconfig.build.json --outDir)" ]; then
            printf 'ui_dist_check_test: FAIL %s: build arguments absent or incorrect\n' "$name"
            failed=1
        fi
        local scratch
        if ! IFS= read -r scratch < "$SCRATCH_LOG"; then
            printf 'ui_dist_check_test: FAIL %s: scratch directory path absent\n' "$name"
            failed=1
        elif [ -d "$scratch" ]; then
            printf 'ui_dist_check_test: FAIL %s: scratch directory was not removed\n' "$name"
            failed=1
        fi
    elif [ -s "$PNPM_LOG" ]; then
        printf 'ui_dist_check_test: FAIL %s: build ran\n' "$name"
        failed=1
    fi
}

new_case
expect equal 0 'ui-dist-check: ui/dist matches a fresh build'

new_case
printf 'different\n' > "$repo/ui/dist/index.js"
commit_fixture
expect content 1 'ui-dist-check: ui/dist does not match a fresh build'
if ! grep -F -q 'index.js' "$repo/stderr"; then
    printf 'ui_dist_check_test: FAIL content: diff diagnostic absent\n'
    failed=1
fi

new_case
printf 'stale\n' > "$repo/ui/dist/extra.js"
commit_fixture
expect extra 1 'ui-dist-check: ui/dist does not match a fresh build'

new_case
rm "$repo/ui/dist/index.js"
commit_fixture
expect missing-file 1 'ui-dist-check: ui/dist does not match a fresh build'

new_case
printf 'different\n' > "$repo/ui/dist/sub/index.d.ts"
commit_fixture
expect nested 1 'ui-dist-check: ui/dist does not match a fresh build'

new_case
rm -rf "$repo/ui/dist"
commit_fixture
expect missing-dist 1 'ui-dist-check: ui/dist is missing; run pnpm -C ui build and commit ui/dist'

new_case
export PNPM_STATUS=1
expect build-failed 1 'ui-dist-check: the build failed'

new_case
build_expected=0
expect argument 2 'usage: ui-dist-check.sh' extra

new_case
printf 'different\n' > "$repo/ui/dist/index.js"
build_expected=0
expect uncommitted 1 'ui-dist-check: ui/dist has uncommitted, untracked or ignored files; commit ui/dist as built'

new_case
mkdir "$repo/ui/dist/new"
printf 'extra\n' > "$repo/ui/dist/new/extra.js"
build_expected=0
expect untracked 1 'ui-dist-check: ui/dist has uncommitted, untracked or ignored files; commit ui/dist as built'
if ! grep -F -qx '?? ui/dist/new/extra.js' "$repo/stderr"; then
    printf 'ui_dist_check_test: FAIL untracked: full status path absent\n'
    failed=1
fi

new_case
printf '/ui/dist/ignored.js\n' > "$repo/.gitignore"
commit_fixture
printf 'ignored\n' > "$repo/ui/dist/ignored.js"
build_expected=0
expect ignored 1 'ui-dist-check: ui/dist has uncommitted, untracked or ignored files; commit ui/dist as built'

new_case
mv "$repo/ui/dist/index.js" "$repo/ui/index.js"
ln -s ../index.js "$repo/ui/dist/index.js"
commit_fixture
build_expected=0
expect symlink 1 'ui-dist-check: ui/dist must hold only regular, non-executable files'

new_case
chmod +x "$repo/ui/dist/index.js"
git -C "$repo" update-index --chmod=+x ui/dist/index.js
git -C "$repo" -c user.name=Test -c user.email=test@example.invalid -c commit.gpgsign=false commit -qm 'Record an executable.'
build_expected=0
expect executable 1 'ui-dist-check: ui/dist must hold only regular, non-executable files'

new_case
expect cleanup 0 'ui-dist-check: ui/dist matches a fresh build'

if [ "$failed" -ne 0 ]; then exit 1; fi
printf 'ui_dist_check_test: all passed\n'
