#!/usr/bin/env bash
# Checks that the cache changes no output: scripts/cache_same.sh DIR..
#
# For each package directory, `gotgan verify`, `test` and `build` run in turn
# three times each: with --no-cache, with the cache as the commands before
# left it (empty at the start), and once more over what that run left. The
# exit code, the bytes of standard output and standard error and the
# executables in target/gotgan must be the same three times. Every proving
# run of the compiler (verify, query, build) must get --cache in the last two
# and not in the first, and the first must make no .bmb-cache.
#
# gotgan is $GOTGAN and the compiler $BMB (defaults: on PATH). The package's
# .bmb-cache and target/gotgan are removed first: give it copies. Exits
# non-zero when anything differs.
set -u

bmb=$(command -v "${BMB:-bmb}") || { echo "cache_same: compiler not found (set BMB)" >&2; exit 2; }
gotgan=$(command -v "${GOTGAN:-gotgan}") || { echo "cache_same: gotgan not found (set GOTGAN)" >&2; exit 2; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The compiler, writing its command words to calls first.
cat > "$work/bmb" <<EOF
#!/usr/bin/env bash
echo "\${1:-} \${2:-}" >> "$work/calls"
exec "$bmb" "\$@"
EOF
chmod +x "$work/bmb"

failed=0
fail() {
    echo "FAIL cache_same $*" >&2
    failed=1
}

# run NAME ARGS..: gotgan's exit code, output and executables, in $work/NAME
run() {
    local name=$1
    shift
    rm -rf "$dir/target/gotgan" "$work/calls"
    : > "$work/calls"
    BMB="$work/bmb" "$gotgan" --package "$dir" "$@" > "$work/$name.out" 2> "$work/$name.err"
    echo $? > "$work/$name.code"
    (cd "$dir" && find target/gotgan -type f -exec sha256sum {} + 2> /dev/null | sort) > "$work/$name.exe"
}

for dir in "$@"; do
    [ -f "$dir/package.json" ] || { echo "cache_same: no package at $dir" >&2; exit 2; }
    rm -rf "$dir/.bmb-cache"
    for command in verify test build; do
        had=0
        [ -e "$dir/.bmb-cache" ] && had=1
        run plain --no-cache "$command"
        [ $command = verify ] && proved=$(cat "$work/plain.code")
        grep -q -e '--cache' "$work/calls" && fail "$dir $command: --no-cache passed --cache to the compiler"
        [ $had -eq 0 ] && [ -e "$dir/.bmb-cache" ] && fail "$dir $command: --no-cache made .bmb-cache"
        for name in first second; do
            run $name "$command"
            grep -E '^(verify|query|build) ' "$work/calls" | grep -qv -e '--cache' &&
                fail "$dir $command: a proving run of the compiler got no --cache"
            for part in code out err exe; do
                cmp -s "$work/plain.$part" "$work/$name.$part" ||
                    { fail "$dir $command: the $name run with the cache differs from --no-cache in $part"; diff "$work/plain.$part" "$work/$name.$part" | head -5 >&2; }
            done
        done
    done
    # A package with nothing proved has nothing to keep.
    [ "$proved" -ne 0 ] || [ -s "$dir/.bmb-cache/defs" ] || fail "$dir: no .bmb-cache/defs was written"
    [ "$(cat "$dir/.bmb-cache/.gitignore")" = "*" ] || fail "$dir: .bmb-cache/.gitignore does not keep the cache out of git"
done
[ $failed -eq 0 ] && echo "ok   cache_same: ${#} package(s), the same output without the cache, with it and over it"
exit $failed
