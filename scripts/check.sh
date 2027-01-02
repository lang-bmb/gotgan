#!/usr/bin/env bash
# Checks gotgan. It builds gotgan from its sources with `$BMB build` (which
# proves them first), then runs it:
#   1. on itself: check and verify pass, and `gotgan build` builds the same
#      executable byte for byte;
#   2. on the hex package (tests/fixtures/hex): check, verify and test pass;
#   3. on failing fixtures, each with its exit code: broken declarations (2),
#      an unproved obligation, an unneeded assume, an unproved termination and
#      undeclared standard library units (verify, 1), a wrong expected test
#      output (test, 1) and a case file outside the format (test, 2);
#   4. on the dependency fixtures (tests/fixtures/deps): a library and an
#      executable that uses it (check, verify, test, build), a chain of three
#      and a diamond (verify), and the failures: a cycle, a missing path, a
#      library unit not named after its package, a dependency with
#      executables, a unit name in two packages, the same package at two
#      directories, a version that does not meet what a package of the
#      closure asks for or cannot be read, an unreadable requirement (2); a package used but not declared, a declared package
#      not used, an escape hatch in a dependency (verify, 1); a call to a
#      package outside the closure, and to a unit by a misspelt name, which
#      the message corrects (check, 1);
#   5. `gotgan new` in a fresh directory, then check, verify and test of the
#      package it wrote, and the names and places `new` refuses (2);
#   6. command lines it refuses (2);
#   7. the cache (scripts/cache_same.sh): on gotgan itself, hex, a package
#      with a dependency and the failing fixtures, verify, test and build give
#      the same bytes without the cache, with it and over it;
#   8. `gotgan fmt` on copies whose indentation was taken away: it gives the
#      package's own files back, writes no file of a dependency, and writes
#      nothing when a program does not pass the checker or a file holds a unit
#      it is not named after (1);
#   9. `gotgan compat` on editions of the package span (tests/fixtures/compat),
#      each made from it by one edit: the same edition, a changed body (of a
#      function and of an impl's function), an added `impl`, a
#      stronger, an incomparable and a weaker contract, definitions added,
#      removed and moved, and changed signatures, bounds, effects, types,
#      constants, spec fns and trait functions; then a changed dependency,
#      function values, and what is not two editions of one library (2). A
#      package that rests on every part of span must prove with each edition
#      called compatible;
#  10. `gotgan unpack` on archives made here with tar and gzip: a good one comes
#      out as it went in; a name that leads out, an absolute name, a symbolic
#      and a hard link, a cut, a changed and a longer archive, a file that is
#      no archive and a directory that exists are refused (2), and none of
#      them leaves anything behind;
#  11. `gotgan pack` on the package hex and on gotgan itself: twice the same
#      bytes, with the sha256 it states, which tar and `gotgan unpack` give
#      back as the package's files; an archive that exists, a file that is
#      missing, one in a directory that cannot be read and a name that is
#      too long are refused (2). `include` adds the
#      files its patterns match and no hidden one; a pattern that cannot be
#      read or matches nothing is refused (2);
#  12. `gotgan add` on archives of this repository's packages: each lands in
#      packages/ as tar reads it, and package.json is the old one with the
#      dependencies and the sha256 of the tar data. A package whose own
#      dependency is not there yet, a directory in its place, an executable
#      and an archive that is not named as its package says are refused (2),
#      and nothing is written. A dependency that came from an archive is
#      replaced by another edition, but not when another package asks for the
#      old one, when a file of it was changed or added, or when package.json
#      has no sha256 for it (2). One that fails at any of its calls leaves
#      the old packages or the new ones (`scripts/faults.py`).
# It runs on copies of this repository's files, so that every cache starts
# empty; gotgan itself is proved with --no-cache.
# Every line gotgan writes on standard output must be a JSON object. The
# compiler is $BMB (default: `bmb` on PATH). Exits non-zero on any mismatch.
set -u

root=$(cd "$(dirname "$0")/.." && pwd)
export BMB=${BMB:-bmb}
if ! command -v "$BMB" > /dev/null 2>&1; then
    echo "check: compiler not found: $BMB (set BMB)" >&2
    exit 2
fi
work=$(mktemp -d)
trap 'wait; rm -rf "$work"' EXIT
failed=0
fresh() { mkdir -p "$1" && tar -C "$root" --exclude=target --exclude=.bmb-cache -cf - package.json packages src tests | tar -C "$1" -xf -; }
fresh "$work/copy"
fixtures="$work/copy/tests/fixtures"

mapfile -t srcs < <(ls "$root"/src/*.bmb "$root"/packages/*/src/*.bmb | sort)
if ! "$BMB" build "${srcs[@]}" -o "$work/gotgan" > "$work/build.log" 2>&1; then
    grep -v '"status":"verified"' "$work/build.log" >&2
    echo "check: gotgan does not build" >&2
    exit 1
fi
gotgan="$work/gotgan"

# expect CODE PATTERN ARGS..: runs gotgan with ARGS and fails the check unless
# it exits with CODE, every line of its standard output is a JSON object, and
# its standard output or standard error holds PATTERN (an extended regular
# expression; empty for none).
expect() {
    local want=$1 pattern=$2
    shift 2
    "$gotgan" "$@" > "$work/out" 2> "$work/err"
    local got=$?
    local why=""
    if [ "$got" -ne "$want" ]; then
        why="exit code $got, expected $want"
    elif ! python3 -c '
import json, sys
for line in open(sys.argv[1]):
    if not isinstance(json.loads(line), dict):
        sys.exit(1)
' "$work/out" 2> /dev/null; then
        why="a line of standard output is not a JSON object"
    elif [ -n "$pattern" ] && ! cat "$work/out" "$work/err" | grep -q -E -e "$pattern"; then
        why="no match for /$pattern/"
    fi
    if [ -n "$why" ]; then
        echo "FAIL gotgan $*: $why" >&2
        sed 's/^/  out: /' "$work/out" >&2
        sed 's/^/  err: /' "$work/err" >&2
        failed=1
    else
        echo "ok   gotgan $*"
    fi
}

# The comparisons of 7 take the longest, so they run beside the rest, on
# copies of their own.
fresh "$work/cached"
f="$work/cached/tests/fixtures"
export GOTGAN=$gotgan
"$root/scripts/cache_same.sh" "$work/cached" > "$work/cached_self.log" 2>&1 &
cached_self=$!
"$root/scripts/cache_same.sh" "$f/hex" "$f/deps/user" "$f/unproved" "$f/escape" "$f/termination" \
    "$f/std_mismatch" "$f/wrong_output" "$f/deps/esc_user" > "$work/cached_fixtures.log" 2>&1 &
cached_fixtures=$!

# 1. gotgan on itself.
expect 0 '"command":"check","package":"gotgan".*"ok":true' --package "$work/copy" check
expect 0 '"command":"verify","package":"gotgan".*"unproved":0,"escapes":0,"trusted":0,"termination_unproved":0.*"ok":true' --package "$work/copy" --no-cache verify
cat "$work/out"
expect 0 '"bin":"gotgan".*"ok":true' --package "$work/copy" build --no-cache
if ! cmp -s "$gotgan" "$work/copy/target/gotgan/gotgan"; then
    echo "FAIL gotgan build: target/gotgan/gotgan differs from the executable bmb build made" >&2
    failed=1
fi

# 2. The hex package.
expect 0 '"command":"check","package":"hex".*"ok":true' --package "$fixtures/hex" check
expect 0 '"command":"verify","package":"hex".*"result_fixed":5,"result_open":5,"no_ensures":\["hex::debug","hex::message","hex::push_debug_char"\],"declared":true,"std":\["num"\],"packages":\[\],"ok":true' --package "$fixtures/hex" verify
expect 0 '"command":"test","package":"hex".*"passed":800,"failed":0,"ok":true' --package "$fixtures/hex" test
cat "$work/out"

# 3. Failing fixtures.
expect 2 'has the member `hex` \(the members are std' --package "$fixtures/decl/other_deps" check
expect 2 'the unit `fn` cannot name a unit' --package "$fixtures/decl/bad_unit" check
expect 2 'unknown member `dependencies`' --package "$fixtures/decl/unknown_member" verify
expect 2 'not MAJOR.MINOR.PATCH' --package "$fixtures/decl/bad_version" test
expect 2 'has the name of a unit of the package' --package "$fixtures/decl/test_unit_clash" check
expect 2 'not a JSON text' --package "$fixtures/decl/not_json" check
expect 2 'cannot read .*/package.json' --package "$fixtures/decl" check
expect 0 '"ok":true' --package "$fixtures/unproved" check
expect 1 '"code":"E0802".*' --package "$fixtures/unproved" verify
expect 1 '"unproved":1,.*"ok":false' --package "$fixtures/unproved" verify
expect 1 '"escapes":1,.*"ok":false' --package "$fixtures/escape" verify
expect 1 '"termination_unproved":1,.*"ok":false' --package "$fixtures/termination" verify
expect 1 'they reach \[num\] and deps.std lists \[str\]' --package "$fixtures/std_mismatch" verify
# A unit that only a contract names may be declared.
expect 0 '"std":\["bytes"\].*"ok":true' --package "$fixtures/spec_std" verify
expect 1 '"line":3,.*"expected":"4\\\\x0a","got":"3\\\\x0a"' --package "$fixtures/wrong_output" test
expect 1 '"line":4,.*"diff":"@@ -1,6 \+1,6 @@\\n b\\n a\\n-m\\n\+n\\n a\\n n\\n a\\n"' --package "$fixtures/wrong_output" test
expect 1 '"passed":1,"failed":2,"ok":false' --package "$fixtures/wrong_output" test
expect 2 'tests/cases.txt:4: an escape other than' --package "$fixtures/bad_cases" test

# 4. Dependencies between packages.
deps="$fixtures/deps"
expect 0 '"command":"check","package":"user","units":2,"dep_units":1,"test_units":1,"packages":\["twice"\],.*"ok":true' --package "$deps/user" check
expect 0 '"command":"verify","package":"user","defs":2,"dep_defs":1,.*"declared":true,"std":\[\],"packages":\["twice"\],"ok":true' --package "$deps/user" verify
expect 0 '"passed":2,"failed":0,"ok":true' --package "$deps/user" test
expect 0 '"bin":"user".*"ok":true' --package "$deps/user" build
if [ "$("$deps/user/target/gotgan/user")" != "20" ]; then
    echo "FAIL the executable user built with its dependency does not write 20" >&2
    failed=1
fi
expect 0 '"command":"check","package":"twice".*"ok":true' --package "$deps/twice" check
expect 0 '"defs":1,"dep_defs":2,.*"packages":\["tb","tc"\],"ok":true' --package "$deps/ta" verify
expect 0 '"defs":1,"dep_defs":3,.*"packages":\["dl","dr","twice"\],"ok":true' --package "$deps/diamond" verify
expect 2 'have a cycle through `cyc_b` and `cyc_a`' --package "$deps/cyc_a" check
expect 2 'the dependency `nowhere` of `missing` .*cannot read' --package "$deps/missing" verify
expect 2 'the unit `helper` of the library `badname` is not named after it' --package "$deps/badname" check
expect 2 'the dependency `badname` of `uses_badname`.*the unit `helper`' --package "$deps/uses_badname" check
expect 2 'the dependency `user` of `uses_exe` .*has executables' --package "$deps/uses_exe" check
expect 2 'the unit `ab_c` is a unit of both `ab` and `ab_c`' --package "$deps/clash" check
expect 2 'the package `twice` is reached at two directories' --package "$deps/diamond_bad" verify
expect 1 'the units of `ta_skip` use the package `tc`, which its deps.packages does not declare' --package "$deps/ta_skip" verify
expect 0 '"packages":\["shape_box","shape"\],"ok":true' --package "$deps/by_field" verify
expect 1 'the units of `by_name` use the package `shape`, which its deps.packages does not declare' --package "$deps/by_name" verify
expect 1 '`unused` declares the package `twice` in deps.packages, but its units use nothing of it' --package "$deps/unused" verify
expect 1 '"escapes":1,.*"packages":\["esc_lib"\],"ok":false' --package "$deps/esc_user" verify
expect 1 '`twice` is not a unit of this package or of a package in its deps.packages' --package "$deps/undeclared" check
expect 1 '"code":"E0304"' --package "$deps/undeclared" verify
expect 1 'deps.packages\); the nearest unit is `twice`' --package "$deps/misspelt" check

expect 2 '`newer` asks for `twice` 0.2, and the package in .*/twice is 0.1.0$' --package "$deps/newer" check
expect 2 '`newer` asks for `twice` 0.2, and the package in .*/twice is 0.1.0$' --package "$deps/newer_deep" verify
expect 2 'zeroed is 00.1.0, which cannot be read as a semantic version' --package "$deps/on_zeroed" check
expect 2 'the `version` `0.1.x.y` is not a version requirement' --package "$deps/bad_want" check

# 5. A new package.
(cd "$work" && "$gotgan" new demo > "$work/new.out" 2>&1) || {
    echo "FAIL gotgan new demo" >&2
    cat "$work/new.out" >&2
    failed=1
}
expect 0 '"command":"check","package":"demo".*"ok":true' --package "$work/demo" check
expect 0 '"command":"verify","package":"demo".*"ok":true' --package "$work/demo" verify
expect 0 '"passed":3,"failed":0,"ok":true' --package "$work/demo" test
expect 2 'File exists' new demo --package "$work/demo"
expect 2 'cannot name a package' new fn --package "$work/x1"
expect 2 'cannot name a package' new driver --package "$work/x2"
expect 2 'cannot name a package' new Demo --package "$work/x3"
expect 2 'did you mean `my_crate`' new my-crate --package "$work/x4"

# 6. Command lines.
expect 2 'usage'
expect 2 'usage' frobnicate
expect 2 'usage' check extra
expect 2 'usage' new
expect 2 'usage' --package
expect 2 'usage' check --no-cache
expect 2 'missing argument for option .--package' check --package
expect 2 'invalid option .--package' --package a --package b check
expect 2 'invalid option .--pakage' --pakage a check
expect 2 'invalid option .-v' check -v
expect 2 'unexpected argument for option .--no-cache' --no-cache=yes verify
expect 2 'usage' -- --package . check
expect 2 'usage' fmt --no-cache
expect 2 'usage' new other --no-cache
expect 2 'usage' compat a
expect 2 'usage' compat a b c
expect 2 'usage' compat a b --no-cache
expect 2 'usage' compat a b --package c

# 7. The cache (the comparisons run since the start).
wait $cached_self || failed=1
cat "$work/cached_self.log"
wait $cached_fixtures || failed=1
cat "$work/cached_fixtures.log"
echo 'not a directory' > "$fixtures/deps/tb/.bmb-cache"
expect 2 'cannot make .*--no-cache runs without it' --package "$fixtures/deps/tb" verify
expect 0 '"ok":true' --package "$fixtures/deps/tb" --no-cache verify

# 8. The normal form. squashed DIR: a copy of the dependency fixtures in DIR
# without any indentation.
squashed() {
    mkdir -p "$1"
    cp -r "$root/tests/fixtures/deps/user" "$root/tests/fixtures/deps/twice" "$1"
    rm -rf "$1"/*/target "$1"/*/.bmb-cache
    find "$1" -name '*.bmb' -exec sed -i 's/^ *//' {} +
}
# same A B WHAT: fails the check unless the files under A and B are the same
same() {
    if ! diff -r -x target -x .bmb-cache "$1" "$2" > "$work/diff"; then
        echo "FAIL gotgan fmt: $3" >&2
        head -20 "$work/diff" >&2
        failed=1
    fi
}
squashed "$work/f1"
squashed "$work/f1.before"
expect 1 '"fmt":false' --package "$work/f1/user" check
expect 0 '"command":"fmt","package":"user","files":3,"written":\[".*src/user.bmb.*\],"ok":true' --package "$work/f1/user" fmt
same "$work/f1/user" "$root/tests/fixtures/deps/user" "the package's files are not in normal form"
same "$work/f1/twice" "$work/f1.before/twice" "a file of a dependency changed"
expect 0 '"files":3,"written":\[\],"ok":true' --package "$work/f1/user" fmt
squashed "$work/f2"
printf 'mod driver {\n#[effects(pure)]\nfn f() -> bool { 1 }\n}\n' > "$work/f2/user/tests/driver.bmb"
cp -r "$work/f2" "$work/f2.before"
expect 1 '"written":\[\],"ok":false' --package "$work/f2/user" fmt
same "$work/f2" "$work/f2.before" "a file was written though a test program does not pass the checker"
squashed "$work/f3"
printf '\n#[summary("Another unit")]\nmod other {\n}\n' >> "$work/f3/user/src/user.bmb"
cp -r "$work/f3" "$work/f3.before"
expect 1 'exactly one unit, named after the file' --package "$work/f3/user" fmt
same "$work/f3" "$work/f3.before" "a file was written though one holds two units"

# 9. Editions. edition PACKAGE NAME EDIT..: the edition $work/ed/NAME/PACKAGE of
# a compat fixture, made by the sed script of each EDIT in turn, every one of
# which must change the unit; its neighbours are the other fixtures.
edition() {
    local package=$1 dir="$work/ed/$2" script
    shift 2
    mkdir -p "$dir"
    cp -r "$root"/tests/fixtures/compat/* "$dir"
    for script in "$@"; do
        cp "$dir/$package/src/$package.bmb" "$work/before.bmb"
        sed -i -e "$script" "$dir/$package/src/$package.bmb"
        if cmp -s "$work/before.bmb" "$dir/$package/src/$package.bmb"; then
            echo "FAIL the edit $script changes nothing in $package" >&2
            failed=1
        fi
    done
}
# judged CODE PATTERN NAME EDIT..: gotgan compat from span to that edition of
# it; reader, which rests on every part of span, must prove with an edition
# that may replace the old one
judged() {
    local want=$1 pattern=$2 name=$3
    shift 2
    edition span "$@"
    expect "$want" "$pattern" compat "$work/ed/base/span" "$work/ed/$name/span"
    if [ "$want" -eq 0 ]; then
        expect 0 '"ok":true' --package "$work/ed/$name/reader" --no-cache verify
    fi
}
edition span base
expect 0 '"defs":18,"same":18,"compatible":0,"added":0,"removed":0,"weakened":0,"signature":0,"changed":0,"undecided":0,"deps_changed":\[\],"ok":true' compat "$work/ed/base/span" "$work/ed/base/span"
judged 0 '"same":18,.*"ok":true' body 's/^        7$/        8/' 's/^        a$/        a + 0/' 's/if a >= b/if a > b/' 's/The larger of/The maximum of/'
# A contract does not depend on the bodies of an impl's functions, nor on what else
# implements the trait.
judged 0 '"same":18,.*"ok":true' impl_body 's/^            0$/            self.hi/'
judged 0 '"same":18,"compatible":0,"added":3,.*"ok":true' impl_added 's/^    spec fn small(/    struct Extra { a: u64 }\n\n    impl Sized for Extra {\n        #[effects(pure)]\n        fn size(self: \&Extra) -> u64 {\n            1\n        }\n    }\n\n&/'
judged 0 '"def":"span::larger","kind":"fn","verdict":"compatible","compatible":true' better 's/a <= 100,/a <= 200,/' 's/ensures r >= a, r >= b/ensures r >= a, r >= b, r == a || r == b/'
judged 0 '"added":2,.*"ok":true' added 's/^    spec fn small(/    #[effects(pure)]\n    fn extra() -> u64 {\n        1\n    }\n\n    struct Extra { a: u64 }\n\n&/'
judged 1 '"def":"span::larger","kind":"fn","verdict":"weakened","compatible":false,"why":"new requires a <= 10, counterexample a = 11' requires 's/a <= 100,/a <= 10,/'
judged 1 '"def":"span::larger",.*"why":"old ensures r >= b, counterexample' ensures 's/ensures r >= a, r >= b/ensures r >= a/'
judged 0 '"def":"span::tiny",.*"verdict":"compatible"' named 's/^        requires x < 10,/        requires small(x),/'
judged 1 '"def":"span::tiny",.*"verdict":"weakened",.*small' unseen 's/^        requires x < 10,/        requires inside(x),/'
judged 1 '"def":"span::small_is_under","kind":"proof fn","verdict":"weakened"' lemma 's/requires x < 5,/requires x < 4,/'
judged 1 '"def":"span::name","kind":"fn","verdict":"removed","compatible":false' removed 's/fn name(/fn title(/'
judged 1 '"def":"span::name",.*"verdict":"signature",.*"why":"parameter 1: `u64` -> `u32`"' signature 's/fn name(x: u64) -> u64/fn name(x: u32) -> u32/'
judged 1 '"def":"span::name",.*"verdict":"weakened",.*"why":".*it has an effect the old one does not declare"' effects 's/effects(alloc)/effects(io)/'
judged 0 '"same":17,"compatible":1,' fewer_effects 's/effects(alloc)/effects(pure)/'
judged 1 '"def":"span::pick","kind":"fn","verdict":"changed",.*"why":"its type parameters or their bounds differ"' bound 's/<T: Sized>/<T: Sized + Mark>/'
# A contract that names a constant of the package is compared by its value.
judged 0 '"def":"span::capped","kind":"fn","verdict":"compatible","compatible":true' capped 's/a <= LIMIT,/a <= LIMIT, a <= 2000,/'
judged 1 '"def":"span::capped",.*"verdict":"weakened",.*"why":"new requires a <= 500, counterexample a = 501' capped_less 's/a <= LIMIT,/a <= LIMIT, a <= 500,/'
# What the solver does not decide within its limit is not called compatible
# (no cube is 3 modulo 7, so nothing is asked for here).
judged 1 '"def":"span::capped","kind":"fn","verdict":"undecided","compatible":false' undecided 's/a <= LIMIT,/a <= LIMIT, a * a % 7 * a % 7 != 3,/'
judged 1 '"def":"span::LIMIT","kind":"const","verdict":"changed"' const 's/LIMIT: u64 = 1000/LIMIT: u64 = 1001/'
judged 1 '"def":"span::small","kind":"spec fn","verdict":"changed"' spec 's/x < 10$/x < 11/'
judged 1 '"def":"span::Span","kind":"type","verdict":"changed"' field 's/hi: u64/top: u64/' 's/\.hi/.top/'
judged 1 '"def":"span::Span","kind":"type","verdict":"changed"' invariant 's/^    #\[invariant(ordered)\]$//'
judged 1 '"def":"<span::Span as span::Sized>::size","kind":"trait fn","verdict":"changed"' impl_fn 's/ensures r <= self.hi/ensures r <= self.hi, r == 0/'
judged 1 '"def":"<span::Span as span::Mark>","kind":"impl","verdict":"removed"' impl '/impl Mark for Span/d'
judged 1 '"kind":"fn","verdict":"changed",.*"why":"it was a fn and is a proof fn"' kind 's/fn name(x: u64) -> u64 {/proof fn name(x: u64) {}/' '/^    #\[effects(alloc)\]$/d' '/proof fn name/,/^    }$/{/^        x$/d;/^    }$/d}'
judged 1 '"checked":false,"ok":false' broken 's/^        7$/        true/'
# The version beside the verdict: a break that a dependent on the old version
# would take, and one that it would not.
expect 1 '"old":"0.1.0","new":"0.1.0","in_range":true,.*"ok":false' compat "$work/ed/base/span" "$work/ed/removed/span"
edition span bumped 's/fn name(/fn title(/'
sed -i 's/"version": "0.1.0"/"version": "0.2.0"/' "$work/ed/bumped/span/package.json"
expect 1 '"old":"0.1.0","new":"0.2.0","in_range":false,.*"ok":false' compat "$work/ed/base/span" "$work/ed/bumped/span"
# The refusals are not idle: reader fails with these.
for name in requires ensures lemma signature effects bound const removed; do
    expect 1 '"code":"E' --package "$work/ed/$name/reader" --no-cache verify
done
# The comparison leaves nothing behind.
if ls "$work"/ed/*/span/target/gotgan/* > "$work/left" 2> /dev/null; then
    echo "FAIL gotgan compat left files behind:" >&2
    cat "$work/left" >&2
    failed=1
fi
# A dependency's own change is named and is not the package's.
expect 0 '"defs":2,"same":2,.*"deps_changed":\["span"\],"ok":true' compat "$work/ed/base/user" "$work/ed/requires/user"
# Function values: a bound's generated name does not count, what it asks does.
edition user fn_moved 's/^    fn apply</    fn aaa<F: Fn(u8) -> u8>(f: F) -> u8 {\n        1\n    }\n\n    #[effects(pure)]\n&/'
expect 0 '"defs":2,"same":2,"compatible":0,"added":1,' compat "$work/ed/base/user" "$work/ed/fn_moved/user"
# A contract that changed in a package that takes function values is compared.
edition user fn_better 's/ensures r >= a,/ensures r >= a, r >= 3,/'
expect 0 '"def":"user::top","kind":"fn","verdict":"compatible","compatible":true' compat "$work/ed/base/user" "$work/ed/fn_better/user"
edition user fn_bound 's/Fn(u64) -> u64/Fn(u64) -> u32/'
expect 1 '"def":"user::apply","kind":"fn","verdict":"changed"' compat "$work/ed/base/user" "$work/ed/fn_bound/user"
expect 2 'is the package `span` and .* is `user`' compat "$work/ed/base/span" "$work/ed/base/user"
expect 2 'has executables' compat "$deps/user" "$deps/user"
expect 2 'cannot read .*/package.json' compat "$work/ed/base/span" "$work/ed"

# 10. Unpacking an archive.
u="$work/unpack"
long=$(printf 'n%.0s' {1..120})
mkdir -p "$u/in/a-1.0/src/$long"
printf 'one\n' > "$u/in/a-1.0/one.txt"
: > "$u/in/a-1.0/empty"
head -c 100000 "$work/copy/src/compat.bmb" > "$u/in/a-1.0/src/$long/big"
ln -s /tmp "$u/in/link"
ln "$u/in/a-1.0/one.txt" "$u/in/a-1.0/two.txt"
pack() { # NAME TAR-ARGS...
    local n=$1
    shift
    tar -C "$u/in" "$@" -cf - 2> /dev/null | gzip -n > "$u/$n.tgz"
}
refused() { # PATTERN NAME
    expect 2 "$1" unpack "$u/$2.tgz" "$u/out-$2"
    if [ -e "$u/out-$2" ]; then
        echo "FAIL gotgan unpack $2: something was written" >&2
        failed=1
    fi
}
pack good --exclude two.txt a-1.0
expect 0 '"files":3' unpack "$u/good.tgz" "$u/out-good"
rm "$u/in/a-1.0/two.txt"
if ! diff -r "$u/in/a-1.0" "$u/out-good/a-1.0" >&2; then
    echo "FAIL gotgan unpack: not what went in" >&2
    failed=1
fi
expect 2 'it exists already' unpack "$u/good.tgz" "$u/out-good"
ln "$u/in/a-1.0/one.txt" "$u/in/a-1.0/two.txt"
pack hard a-1.0
refused '(one|two).txt. is neither a file nor a directory' hard
pack soft a-1.0/empty link
refused 'link. is neither a file nor a directory' soft
pack up -P --transform 's,^a-1.0/one.txt,a/../../one.txt,' a-1.0/empty a-1.0/one.txt
refused 'does not stay inside' up
pack root -P --transform "s,^a-1.0/one.txt,$u/out-abs," a-1.0/one.txt
refused 'does not stay inside' root
head -c 300 "$u/good.tgz" > "$u/cut.tgz"
refused 'cut off' cut
{ cat "$u/good.tgz"; echo; } > "$u/more.tgz"
refused 'something follows' more
{ head -c -8 "$u/good.tgz"; printf 'abcdefgh'; } > "$u/changed.tgz"
refused 'checksum is wrong' changed
echo 'not an archive' > "$u/plain.tgz"
refused 'not gzip data' plain
expect 2 'No such file' unpack "$u/none.tgz" "$u/out-none"
expect 2 'usage' unpack "$u/good.tgz"

# 11. Packing a package.
for d in "$fixtures/hex" "$work/copy"; do
    n=$(basename "$d")
    a="$work/$n.crate"
    expect 0 '"command":"pack"' --package "$d" pack "$a"
    if ! grep -q "\"sha256\":\"$(sha256sum "$a" | cut -d' ' -f1)\"" "$work/out"; then
        echo "FAIL gotgan pack $n: not the archive's sha256" >&2
        failed=1
    fi
    expect 0 '"command":"pack"' --package "$d" pack "$a.2"
    expect 0 '"command":"unpack"' unpack "$a" "$work/$n.out"
    mkdir "$work/$n.tar"
    if ! cmp "$a" "$a.2" >&2 || ! tar -xzf "$a" -C "$work/$n.tar" || ! diff -r "$work/$n.out" "$work/$n.tar" >&2; then
        echo "FAIL gotgan pack $n: not the same archive twice, or not what tar reads" >&2
        failed=1
    fi
    if [ $(($(stat -c %s "$a") * 10)) -ge $(($(zcat "$a" | wc -c) * 7)) ]; then
        echo "FAIL gotgan pack $n: the archive is not compressed" >&2
        failed=1
    fi
    if diff -r "$work/$n.out"/*/ "$d" | grep -v '^Only in '"$d"; then
        echo "FAIL gotgan pack $n: not the package's files" >&2
        failed=1
    fi
done
expect 2 'File exists' --package "$fixtures/hex" pack "$work/hex.crate"
cp -r "$fixtures/hex" "$work/lack"
rm "$work/lack/src/hex.bmb"
expect 2 'src/hex.bmb: No such file' --package "$work/lack" pack "$work/lack.crate"
cp -r "$fixtures/hex" "$work/wide"
: > "$work/wide/LICENSE-$long"
expect 2 'longer than 100 bytes' --package "$work/wide" pack "$work/wide.crate"
including() {
    rm -rf "$work/more"
    cp -r "$fixtures/hex" "$work/more"
    mkdir -p "$work/more/docs/deep/.hidden" "$work/more/other"
    touch "$work/more/docs/a.md" "$work/more/docs/b.txt" "$work/more/docs/.c.md" \
        "$work/more/docs/deep/d.md" "$work/more/docs/deep/.hidden/e.md" "$work/more/other/f.md"
    sed -i "0,/{/s||{ \"include\": $1,|" "$work/more/package.json"
}
including '["docs/**/*.md"]'
expect 0 '"command":"pack"' --package "$work/more" pack "$work/more.crate"
if [ "$(tar -tzf "$work/more.crate" | grep '\.md$' | grep -v ORIGIN | tr '\n' ' ')" != "hex-0.1.0/docs/a.md hex-0.1.0/docs/deep/d.md " ]; then
    echo "FAIL gotgan pack include: not the files the pattern matches" >&2
    failed=1
fi
# What cannot be looked at may hold a file that the pattern matches: it is not left out without a word.
including '["docs/**/*.md"]'
ln -s loop "$work/more/docs/loop"
ln -s loop "$work/more/other/loop"
ln -s nothing "$work/more/docs/gone"
expect 2 'docs/loop: ' --package "$work/more" pack "$work/loop.crate"
rm "$work/more/docs/loop"
expect 0 '"command":"pack"' --package "$work/more" pack "$work/loop.crate"
ln -s nothing "$work/more/docs/gone.md"
expect 2 'docs/gone.md: No such file' --package "$work/more" pack "$work/gone.crate"
rm "$work/more/docs/gone.md"
if [ "$(id -u)" != 0 ]; then
    chmod 000 "$work/more/docs/deep"
    expect 2 'docs/deep/: ' --package "$work/more" pack "$work/shut.crate"
    chmod 700 "$work/more/docs/deep"
fi
including '["docs/*.md", "other/*.txt"]'
expect 2 'no file matches `other/\*.txt`' --package "$work/more" pack "$work/none.crate"
including '["docs/a**"]'
expect 2 'a \*\* is not a whole component' --package "$work/more" pack "$work/none.crate"
including '["[a-"]'
expect 2 'a \[ has no \]' --package "$work/more" check
expect 2 'usage' pack

# 12. Taking a package from an archive.
for n in inflate deflate gzip tar; do
    expect 0 '"command":"pack"' --package "$root/packages/$n" pack "$work/$n.pkg"
done
adding() {
    rm -rf "$work/taker"
    cp -r "$fixtures/hex" "$work/taker"
}
adding
cp "$work/taker/package.json" "$work/before.json"
expect 2 'add it first' --package "$work/taker" add "$work/gzip.pkg"
if [ -e "$work/taker/packages" ] || ! cmp "$work/before.json" "$work/taker/package.json" >&2; then
    echo "FAIL gotgan add: something was written by an add that was refused" >&2
    failed=1
fi
for n in tar inflate deflate gzip; do
    expect 0 '"command":"add"' --package "$work/taker" add "$work/$n.pkg"
    if ! grep -q "\"sha256\":\"$(zcat "$work/$n.pkg" | sha256sum | cut -d' ' -f1)\"" "$work/out"; then
        echo "FAIL gotgan add $n: not the sha256 of the tar data" >&2
        failed=1
    fi
    mkdir -p "$work/$n.want"
    tar -xzf "$work/$n.pkg" -C "$work/$n.want" --strip-components=1
    if ! diff -r "$work/$n.want" "$work/taker/packages/$n" >&2; then
        echo "FAIL gotgan add $n: not the files of the archive" >&2
        failed=1
    fi
done
if ! python3 - "$work/before.json" "$work/taker/package.json" <<'P'
import json, sys
a, b = (json.load(open(p)) for p in sys.argv[1:])
got = b["deps"].pop("packages")
sys.exit(not (a == b and list(got) == ["deflate", "gzip", "inflate", "tar"]
              and all(v["path"] == "packages/" + k and len(v["sha256"]) == 64 for k, v in got.items())))
P
then
    echo "FAIL gotgan add: package.json is not the old one with the four dependencies" >&2
    failed=1
fi
cp -r "$work/taker" "$work/sums"
sed -i 's/"sha256": "[0-9a-f]/"sha256": "X/' "$work/sums/package.json"
expect 2 'is not 64 lower-case hexadecimal digits' --package "$work/sums" check
cp -r "$work/taker" "$work/again"
expect 0 '"was":' --package "$work/again" add "$work/tar.pkg"
if ! diff -r "$work/taker" "$work/again" >&2; then
    echo "FAIL gotgan add: the same archive twice is not the same package" >&2
    failed=1
fi
cp -r "$root/packages" "$work/loose"
sed -i 's/, "version": "[0-9.]*" }/ }/' "$work/loose/deflate/package.json"
expect 2 'the dependency `inflate` has no `version`' --package "$work/loose/deflate" pack "$work/loose.pkg"
newer() {
    cp -r "$root/packages/$1" "$work/newer-$1"
    sed -i "0,/\"version\": \"[0-9.]*\"/s//\"version\": \"$2\"/" "$work/newer-$1/package.json"
    # Without its tests: a directory that the new edition does not have must go too.
    rm -r "$work/newer-$1"/LICENSE* "$work/newer-$1/tests"
    python3 - "$work/newer-$1/package.json" <<'P'
import json, sys
d = json.load(open(sys.argv[1]))
del d["tests"]
json.dump(d, open(sys.argv[1], "w"), indent=2)
P
    echo new > "$work/newer-$1/CHANGELOG.md"
    expect 0 '"command":"pack"' --package "$work/newer-$1" pack "$work/newer-$1.pkg"
}
newer tar 0.1.99
newer inflate 0.2.0
expect 0 '"version":"0.1.99","was":"0.1.' --package "$work/again" add "$work/newer-tar.pkg"
mkdir "$work/newer.want"
tar -xzf "$work/newer-tar.pkg" -C "$work/newer.want" --strip-components=1
if ! diff -r "$work/newer.want" "$work/again/packages/tar" >&2; then
    echo "FAIL gotgan add: a replaced package is not the archive's" >&2
    failed=1
fi
# What was built of a package stays when it is replaced; and an add of which any
# one call fails, or all from there on, or which is ended there, leaves the old
# packages or the new ones, and can be run again.
cp -r "$work/taker" "$work/built"
mkdir "$work/built/packages/tar/target"
echo built > "$work/built/packages/tar/target/file"
expect 0 '"was":' --package "$work/built" add "$work/newer-tar.pkg"
if [ "$(cat "$work/built/packages/tar/target/file")" != built ] || [ -e "$work/built/.gotgan-add" ]; then
    echo "FAIL gotgan add: the build directory of a replaced package is gone, or the stage is not" >&2
    failed=1
fi
cp -r "$fixtures/hex" "$work/first"
expect 0 '"command":"add"' --package "$work/first" add "$work/tar.pkg"
clang -shared -fPIC -O1 -o "$work/faults.so" "$root/tests/faults.c"
if ! python3 "$root/scripts/faults.py" "$gotgan" "$work/faults.so" "$work" "$work/first" "$work/newer-tar.pkg" "$work/inflate.pkg" >&2; then
    echo "FAIL gotgan add: an add that fails on its way leaves half a package" >&2
    failed=1
fi
rm -rf "$work/keep"
cp -r "$work/again" "$work/keep"
expect 2 '`(deflate|gzip)` depends on `inflate`: it asks for 0.1 and there is 0.2.0' --package "$work/again" add "$work/newer-inflate.pkg"
echo mine > "$work/again/packages/tar/notes.txt"
echo mine > "$work/keep/packages/tar/notes.txt"
expect 2 'holds `tar-0.1.99/notes.txt`, which did not come with it' --package "$work/again" add "$work/tar.pkg"
rm "$work/again/packages/tar/notes.txt" "$work/keep/packages/tar/notes.txt"
echo mine >> "$work/again/packages/tar/CHANGELOG.md"
echo mine >> "$work/keep/packages/tar/CHANGELOG.md"
expect 2 'packages/tar was changed since it was added' --package "$work/again" add "$work/tar.pkg"
if ! diff -r "$work/keep" "$work/again" >&2; then
    echo "FAIL gotgan add: something was written by a replacement that was refused" >&2
    failed=1
fi
# Two packages that ask for each other's new editions go in together, or neither does; so do three, unless in a circle.
cp -r "$root/packages" "$work/pair"
python3 - "$work/pair" <<'P'
import json, sys
def edit(name, version, deps):
    path = f"{sys.argv[1]}/{name}/package.json"
    d = json.load(open(path))
    d["version"] = version
    for dep, want in deps.items():
        d["deps"]["packages"][dep] = {"path": f"../{dep}", "version": want}
    json.dump(d, open(path, "w"), indent=2)
edit("deflate", "0.9.0", {})
edit("gzip", "0.9.0", {"deflate": "0.9"})
P
for n in deflate gzip; do
    expect 0 '"command":"pack"' --package "$work/pair/$n" pack "$work/pair-$n.pkg"
done
python3 - "$work/pair/inflate/package.json" <<'P'
import json, sys
d = json.load(open(sys.argv[1]))
d["deps"].setdefault("packages", {})["gzip"] = {"path": "../gzip", "version": "0.9"}
json.dump(d, open(sys.argv[1], "w"), indent=2)
P
expect 0 '"command":"pack"' --package "$work/pair/inflate" pack "$work/pair-inflate.pkg"
rm -rf "$work/keep" "$work/both"
cp -r "$work/taker" "$work/both"
expect 2 '`gzip` depends on `deflate`: it asks for 0.9 and there is .*in the same command' --package "$work/both" add "$work/pair-gzip.pkg"
expect 2 '`gzip` depends on `deflate`: it asks for .* and there is 0.9.0; add both' --package "$work/both" add "$work/pair-deflate.pkg"
expect 2 'two of the archives hold the package `gzip`' --package "$work/both" add "$work/pair-gzip.pkg" "$work/pair-gzip.pkg"
expect 2 'in a circle' --package "$work/both" add "$work/pair-gzip.pkg" "$work/pair-deflate.pkg" "$work/pair-inflate.pkg"
expect 2 '' --package "$work/both" add "$work/pair-gzip.pkg" "$work/pair-deflate.pkg" "$work/odd-none.pkg"
if ! diff -r "$work/taker" "$work/both" >&2; then
    echo "FAIL gotgan add: something was written by an add of several that was refused" >&2
    failed=1
fi
expect 0 '"package":"deflate","version":"0.9.0"' --package "$work/both" add "$work/pair-gzip.pkg" "$work/pair-deflate.pkg"
expect 0 '"package":"gzip","version":"0.9.0","was":"0.9.0"' --package "$work/both" add "$work/pair-deflate.pkg" "$work/pair-gzip.pkg"
cp -r "$work/taker" "$work/bare"
sed -i 's/, "sha256": "[0-9a-f]*"//g' "$work/bare/package.json"
expect 2 'already, without a `sha256`' --package "$work/bare" add "$work/tar.pkg"
adding
mkdir -p "$work/taker/packages/tar"
expect 2 'packages/tar exists already' --package "$work/taker" add "$work/tar.pkg"
adding
mkdir "$work/odd"
cp -r "$root/packages/tar" "$work/odd/tar-9.9.9"
tar -czf "$work/odd.pkg" -C "$work/odd" tar-9.9.9
expect 2 'it is not a package' --package "$work/taker" add "$work/odd.pkg"
expect 2 'has an executable' --package "$work/taker" add "$work/copy.crate"
expect 2 'usage' --package "$work/taker" add

if [ $failed -eq 0 ]; then
    echo "check: ok"
else
    echo "check: FAILED"
fi
exit $failed
