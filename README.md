# gotgan

The package manager of the BMB language. `gotgan` is to `bmb` what `cargo` is to `rustc`: the compiler works on files and workspaces, and `gotgan` works on packages. It reads a package's declaration (`package.json`), finds the package's files, and runs the compiler on them to check, prove, test and build the package. `gotgan` is itself written in BMB, and it is a package: it checks and proves itself.

**Status.** For now gotgan is working material for the language's own development and measurement. It is not yet declared usable by others, and its commands and declaration format will change. There is no registry and no fetching: a package may depend on other packages only by the path of their directory (a version requirement is checked against what is there, never used to choose), and on the standard library units that the compiler carries.

## A package

```
<dir>/
  package.json      the declaration (below)
  src/<unit>.bmb    one file per unit, holding `mod <unit>`, in normal form (bmb fmt)
  tests/            test units (tests/<unit>.bmb) and case files (below)
  ORIGIN.md         where the package comes from, its licence and attribution
```

## The declaration

`package.json` is one JSON object. A member that is not listed here, a member of the wrong kind, a value that breaks a rule below, or a member name written with an escape or given twice is an error (exit code 2) that names it.

| Member | Required | Value |
| --- | --- | --- |
| `name` | yes | the package name: 1 to 64 bytes of lower-case ASCII letters, digits and `_`, the first a letter |
| `version` | yes | `MAJOR.MINOR.PATCH`, three runs of decimal digits |
| `summary` | yes | text: what the package is, in one sentence |
| `licence` | no | text: the licence of the package |
| `units` | yes | a non-empty array of distinct unit names. Each is a name as above that is not a reserved word of the language and not `std`; unit `u` is the file `src/u.bmb`. In a package without `bin` (a library) every unit must be named after the package: `NAME` or `NAME_...` (see Dependencies) |
| `deps` | no | an object with the members `std` and `packages`, both optional. `std`: an array of distinct units of the standard library (`base64`, `bytes`, `collections`, `crc32`, `intern`, `json`, `num`, `sha256`, `slice`, `str`, `utf8`). `packages`: an object mapping the name of each package depended on (a name as above, not the package's own) to an object with the member `path`, the non-empty path of that package's directory, relative to this package's directory (or absolute), and optionally `version`, the version requirement the package there must meet, written and read as Cargo's (`"1.2"` is `^1.2`; `"=1.2.3"`, `">=1.2, <2"`). What both must list is checked by `gotgan verify` (see Dependencies). Any other member of `deps` or of a dependency is an error |
| `origin` | no | an object describing where a ported package comes from (crate, version, repository, commit, licence). It is kept as written and not read |
| `bin` | no | an object with at most one member: the name of the package's executable (a name as above) and its entry unit, the unit of `units` that holds its `fn main`. At most one, because the compiler reads the units of a package as one program, and a program has one `fn main` (E0702). A package with `bin` cannot be a dependency |
| `tests` | no | an array of test suites, each an object with exactly the members `units`, `cases` and `format` (below) |
| `include` | no | an array of distinct patterns: the files `gotgan pack` puts in the archive besides those it takes by itself. A pattern is held against the name of each file in the package's directory, such as `docs/guide.md`: `*` stands for any characters but `/`, `**` for any directories, `?` for one character and `[a-z]` for one of a set. A name with a component that begins with `.` is matched only by a pattern with that `.`. A pattern that matches no file is an error of `pack` |

A test suite:

| Member | Value |
| --- | --- |
| `units` | a non-empty array of distinct test unit names (names that can name a unit, none of them a unit of the package); unit `t` is the file `tests/t.bmb`. The package's units (but the entry unit of its executable, which has its own `fn main`), its dependencies' units and these are built together into one program, the suite's driver |
| `cases` | a non-empty array of distinct file names in `tests/` (1 to 64 bytes of ASCII letters, digits, `_`, `-` and `.`, the first not a dot) |
| `format` | `"args|stdin|stdout"`, the one case format so far |

What a valid declaration is, is stated in the source as the type invariant of `decl::Package` (`spec fn valid` in `src/decl.bmb`), and `decl::parse` is proved to give only values of that type, so what the two tables say about the name, the version, the units and the naming rule of a library, the standard library units, the packages depended on (distinct names, none the package itself, non-empty paths, requirements that can be read), the executable and the test suites is proved to hold of every declaration gotgan accepts. The kinds of `licence` and `origin` are checked but not part of that statement, and what `deps` must list is checked by `gotgan verify`.

### The case format `args|stdin|stdout`

One case per line, `ARGS|STDIN|STDOUT`: `ARGS` are the arguments of the driver, separated by spaces or tabs; `STDIN` is what the driver reads on its standard input; `STDOUT` is what it must write on its standard output. The line is cut at its first two `|`, so `STDOUT` may hold `|`. `STDIN` and `STDOUT` are written with the escapes `\\` (a backslash), `\xHH` (the byte with the two hexadecimal digits `HH`), `\n`, `\r` and `\t`; any other backslash is an error. These are the escapes of `printf %b` that the files use, with the same meaning. Empty lines and lines that start with `#` are skipped. A case passes when the driver exits with 0 and writes exactly the expected bytes. Each case runs the driver once, with no shell in between.

The `hex` package of `bmb-packages` runs its tests with `tests/run.sh`. The same tests are declared by adding this member to its `package.json` (the copy in `tests/fixtures/hex` has it):

```json
  "tests": [
    {
      "units": ["driver"],
      "cases": ["cases.txt", "reference.txt"],
      "format": "args|stdin|stdout"
    }
  ],
```

## Commands

```
gotgan [--package DIR] check | fmt | [--no-cache] verify | [--no-cache] test | [--no-cache] build | new NAME
gotgan compat OLD NEW
gotgan [--package DIR] pack ARCHIVE
gotgan unpack ARCHIVE DIR
gotgan [--package DIR] add ARCHIVE..
```

The package is the directory `DIR` (default: the current directory). An option may stand in any place and its value after a space or an `=`; what follows `--` is no option. Every command first reads the closure of the package's dependencies (see Dependencies) and passes the compiler the files of the package and of every package in the closure. The compiler is the value of `BMB`, or `bmb` on `PATH`. Results are JSON objects, one per line, on standard output: the compiler's diagnostic rows as the compiler writes them, then one row for the command (`{"command":..,"package":..,..,"ok":..}`). Human-readable messages go to standard error. When a diagnostic names an unknown `A::..` and `A` is a unit of no package of the closure, gotgan adds that a call to another package needs it in `deps.packages`. Exit codes: 0 the package passes, 1 it fails, 2 a usage error, a declaration (the package's or a dependency's) that cannot be read or is not valid, a closure that is not usable (below), or a case file that cannot be read or is not in its format.

- `gotgan check`: `bmb fmt --check` and `bmb check` on the files of the package and its closure, and on the files of each test suite's program. The row gives `units`, `dep_units`, `test_units`, `packages` (the closure but the package), `fmt`, `check`.
- `gotgan fmt`: writes the package's own files (its units and test units) in normal form, in place, and no file of a dependency. `bmb fmt` checks a program before it prints it, so a file that calls another package can not be printed alone; gotgan passes it the files of the closure and takes the package's own out of the result. Nothing is written unless every program of the package passes the checker and every file holds exactly one unit, named after it. The normal form has no comments: a `//` comment does not survive (`///` is the input form of `#[summary]`, which does). The row gives `files` (the package's files in normal form) and `written` (the ones that changed).
- `gotgan verify`: `bmb reads` on the files of the package and its closure, which says at once when a package does not declare what it uses, then `bmb verify` on them. It fails when a definition is not proved; when a definition anywhere in the closure, the standard library's included, has an escape hatch, a trust level `assumed` or `external`, or `"termination":"unproved"`; or when a package of the closure does not declare exactly what its units use (see Dependencies). The row gives `defs`, `dep_defs` and `std_defs` (the definitions proved, of the package, of the other packages of the closure and of the standard library), `obligations`, `rlimit` (the sum) and `rlimit_max` (the largest single query) over the package's own definitions, `unproved`, `escapes`, `trusted`, `termination_unproved` (all four must be 0), `result_fixed`, `result_open` and `no_ensures` (below), `declared`, `std` (the package's `deps.std`) and `packages`.

  How wide the contracts are: when everything is proved, the package's own functions are counted by what `bmb lint --select W0918` says of their contracts. `result_fixed` counts those whose contract is proved to allow one result only, `result_open` those for which that is not proved (the contract may still fix the result), and `no_ensures` names those with no `ensures`: a caller learns nothing from such a function, whatever is proved of the ones it calls. They do not change the verdict, and are left out when the compiler is too old to say.

  How the escape hatches are found: the row of `bmb verify` for a definition carries `escapes` (the number of `assume` statements and `#[external_body]` attributes it holds, needed by the proof or not, counted by the compiler on the syntax tree, not by matching text), `trust` when its proof rests on one, and `termination` when that is not proved. So one proof run decides (`tests/fixtures/escape` and `tests/fixtures/termination`); a compiler whose rows do not carry these is too old for gotgan.
- `gotgan test`: for each test suite, `bmb build` of the suite's program (above) into `DIR/target/gotgan/<first test unit>` (the build proves everything first), then each case of each case file, in order, run through that driver. A row for each case that fails (`file`, `line`, `args`, `status`, `expected`, `got` and `stderr`, the bytes written in the escapes above plus `\xHH` for every byte outside printable ASCII; when what was expected and what came are both UTF-8 and one has more than one line feed, `diff` in place of `expected` and `got`: the lines that differ, in the unified form) and a row for each suite (`built`, `passed`, `failed`).
- `gotgan build`: `bmb build` of the files of the package and its closure into `DIR/target/gotgan/<name>` for the executable of `bin`.
- `gotgan new NAME`: writes a new package `NAME` into the directory `NAME`, or `DIR` with `--package DIR`: `package.json` (with `licence` and `origin` to fill in), `src/NAME.bmb` with one proved function, a test suite (`tests/driver.bmb`, which reads only its argument, and `tests/cases.txt`, whose header names its format) that passes, and an `ORIGIN.md` to fill in; all of it in normal form. It writes no file that exists, and refuses a name that cannot name a unit or is `driver` (the skeleton's test unit); for a name with `-` it suggests the spelling with `_`.

- `gotgan compat OLD NEW`: whether the edition of a library in the directory `NEW` may replace the one in `OLD` for every package that depends on it (see Editions).
- `gotgan pack ARCHIVE`: writes the package into the new file `ARCHIVE`, a gzip-compressed tar archive whose names begin with `NAME-VERSION/`. It holds `package.json`, the files at the top named `ORIGIN.md`, `README.md`, `CHANGELOG.md` or `LICENSE...`, the units, the units and case files of the tests, and the files the patterns of `include` match; not the packages it depends on. The data is compressed with the package `deflate`. The same files always give the same bytes, and the row states their `sha256`. That reading the archive gives these files back is proved. A name over 100 bytes is refused, and so is a directory that cannot be read where a pattern of `include` could match (a link to nothing is passed over, unless a pattern matches it). A dependency without a `version` is refused, since the archive leaves the directories beside it behind.
- `gotgan unpack ARCHIVE DIR`: writes the files of a gzip-compressed tar archive (a `.crate` or `.tar.gz` file) into the new directory `DIR`. The whole archive is read and judged before anything is written. It is refused (exit code 2) when its checksums or its form are wrong, when something follows it, when it holds more than 512 MiB, when it holds anything but files and directories (so no links), or when a name in it is absolute, has a component `..` or is not UTF-8. That every name written stays below `DIR` is proved. No file is written over, and `DIR` must not exist. Permissions and times are not kept. When writing itself fails, what was written stays there.
- `gotgan add ARCHIVE..`: takes the package in each archive that `gotgan pack` made into `packages/NAME` and names it in `deps.packages` of `package.json`, with the edition `MAJOR.MINOR` and, as `sha256`, the SHA-256 of the archive's tar data. The rest of `package.json` keeps its bytes. Several archives go in together: they are judged as they stand after all of them are in, so packages that ask for each other's new editions can be replaced at once, and either all go in or none does. Every archive is read whole and judged as `unpack` does, and nothing is written (exit code 2) when its names are not below `NAME-VERSION/` as its `package.json` says, when the package has an executable, when `packages/NAME` exists and is no dependency, or when a package that it depends on is not in `packages/` in an edition that it takes: the message names that one, to be added first or in the same command. Two archives of one package, and packages that would depend on each other in a circle, are refused. A dependency that `add` made is replaced: its files are taken away and the new ones written, and the row gives the old version as `was`. That is refused when the directory is not what the archive gave (packed again it does not have the `sha256`, or it holds a file besides), so nothing written by hand is lost, and when another dependency that stays asks for an edition that the new version does not meet. Whether the contracts of the two editions agree is what `gotgan compat` answers. When writing itself fails, what was written stays there. The packages are written beside what is there, in `.gotgan-add`, and moved to their places when all of them and the new `package.json` are written; what was built of a package that is replaced stays. An add that fails on its way, on a full disk for one, is undone, and one that was ended is undone by the next.

### Editions

The `version` in a declaration is what its author says; whether a new edition may replace an old one is judged by the contracts. `gotgan compat OLD NEW` compares the definitions of the package's own units, and only those. It answers; it changes no version and stops no other command. It compares contracts and does not prove either edition: run `gotgan verify` on both.

A dependent can name everything in a library's units, so every definition of the old edition must be in the new one at the same path. A row for each definition that is not the same gives `def`, `kind`, `verdict`, `compatible` and, for a difference, `why`:

| `verdict` | Meaning | `compatible` |
| --- | --- | --- |
| (no row) | the same: at most the body of a function or a summary changed | |
| `added` | only the new edition has it | true |
| `compatible` | the contract of the `fn` or `proof fn` changed, and the new one promises all that the old one did and asks for no more | true |
| `weakened` | it asks for more, promises less or has an effect the old one does not declare; `why` gives the clauses with counterexamples | false |
| `signature` | its parameters or its result differ | false |
| `changed` | its kind, or its type parameters or their bounds differ, or it is a `spec fn`, a constant, a type, a trait or a function of a trait and is not the same: a dependent's proof may rest on all of it | false |
| `removed` | the new edition does not have it (a renamed definition is removed and added) | false |
| `undecided` | the compiler could not compare the two contracts, for the reason in `why` | false |

Contracts are compared by `bmb weaken --readers` with no predicate revealed, so the answer holds for a dependent whatever its `#[uses]` lists: a contract rewritten with a predicate that means the same but that a caller sees by name only is `weakened`. **What is not decided is not called compatible.** The compiler does not decide a changed contract when the solver reaches its limit, or when the old contract cannot be stated beside the new edition (the compiler's documentation of `bmb weaken` lists when).

The last row gives `old` and `new` (the versions), `in_range` (whether the new version meets the requirement written as the old one, as a dependent states by default: with `ok` false it means that the version must rise further, since such a dependent would take the new edition and may not prove), `checked` (whether both editions pass `bmb check`; when one does not, its diagnostics come first and nothing is compared), `defs` (the definitions of the old edition), the count of each verdict, `deps_changed` (the packages of the two closures whose sources differ; they are not compared, so run `gotgan compat` on each) and `ok`. The exit code is 0 when every definition is the same, compatible or added, 1 when not, and 2 when `OLD` and `NEW` are not two editions of one library: declarations that cannot be read, different names, or executables, which no package depends on. While it runs it writes in `NEW/target/gotgan`.

One thing it does not see: a method or a trait that is added can change what `x.f()` means in a dependent that has a trait of its own with an `f` for that type.

### The cache

`verify`, `test` and `build` pass the compiler `--cache DIR/.bmb-cache`, so a definition proved before, of the package or of its dependencies, is not proved again while nothing it reads has changed, by whichever of the three commands it was proved. Each package has its own cache: a dependency is proved once for each package that is worked on. gotgan makes the directory with a `.gitignore` that keeps all of it out of git, and it can be deleted at any time.

What gotgan says does not depend on it: `scripts/cache_same.sh` compares the exit code, the output and the executables without the cache, with it and over it. But whoever can write the cache can mark an obligation proved, so its files are trusted as much as the sources (the compiler's `docs/threat-model.md`, "The proof caches"). **A verdict to be recorded is made with `--no-cache`**, which reads and writes no cache.

## Dependencies

A package calls another package's functions by their unit paths (`hex::encode(..)`), and declares it:

```json
  "deps": {
    "std": ["num"],
    "packages": {
      "hex": { "path": "../hex", "version": "0.1" }
    }
  },
```

A dependency has a `path`, optionally a `version` (a requirement as Cargo writes them) and optionally a `sha256` (64 lower-case hexadecimal digits, written by `gotgan add`).

No compiler support is involved: gotgan reads the declaration at each path, follows the dependencies of the dependencies (the closure), and passes the compiler the unit files of every package of the closure together with the package's own (never their test units). All the units of a dependency are visible to the caller. gotgan refuses (exit code 2), saying which package and why:

- a declaration in the closure that cannot be read or is not valid, or that is not named as the dependency that points at it;
- a dependency with `bin`: a package with an executable cannot be a dependency;
- a package whose version does not meet the requirement of some package of the closure that depends on it (`edition::judge`, on the package `semver`, is proved to say yes only when the version text and the requirement text, as `semver` reads them, match, and no only when they do not), or is not a semantic version where a requirement is stated;
- a cycle of dependencies (found over the graph that has been read; `resolve::order` is proved to return, when it finds no cycle, a ranking under which every dependency edge goes down, which is a certificate that there is none);
- the same package reached at two different directories. Directories are compared after a lexical normalization (empty and `.` components dropped, `..` taking away the component before it), so `../twice` and `./../twice/` from the same directory are the same, but a symbolic link is not followed: there is no call in the system interface that gives the canonical path or the current directory;
- a unit name in two packages of the closure (`resolve::first_repeat`, proved to return none only when the names are distinct).

**The naming rule.** The units of a package and of all its dependencies share one namespace, so every unit of a library (a package without `bin`) must be named `NAME` or start with `NAME_`, where `NAME` is the package's name. It is part of the validity of a declaration, so every command refuses a library that breaks it, and a dependency that breaks it is refused where it is read. A package with `bin` is exempt for its own units (gotgan itself has units `decl`, `text`, ..) and can not be a dependency. With the rule and distinct package names, unit names are distinct, except for packages named `a` and `a_b`, where `a`'s unit `a_b` meets `a_b`'s: the clash check reports it.

**What `deps` must list, exactly.** `gotgan verify` reads, with `bmb reads`, the read set of every definition of the closure, and attributes each definition to its package by its unit. For each package `P` of the closure (the package itself and every dependency):

- `P`'s `deps.packages` must be the packages, other than `P`, whose functions the definitions of `P`'s units call, or whose types they name. A package whose type is only reached through the fields of a type of another package, with its name nowhere in `P`, need not be declared, and may be (`tests/fixtures/deps/by_field`, `by_name`). A package that `P` reaches only through another one need not be declared by `P`, and may be (`gotgan add` names it, to keep its edition and its `sha256`); a package whose units `P` uses directly must be declared even when it is also reached through another (`tests/fixtures/deps/ta_skip`); a declared package that `P`'s units neither use nor name and no other package of the closure depends on is an error (`tests/fixtures/deps/unused`). Specifications and declarations that come with a callee's contract do not count.
- `P`'s `deps.std` must be exactly the standard library units that `P`'s units reach: the ones they use directly, and those that these reach in turn inside the standard library (`json` reaches `num` and `utf8`). The standard library units reached only through another package are not declared by `P`; that package declares them. A unit that only `P`'s specifications name, such as `std::bytes::prefix` in a contract, may be declared and need not be: a contract that `P` calls through brings such names too.

Each mismatch is a failure of `gotgan verify` (exit code 1), named on standard error. A call to a package outside the closure is an unknown name for the compiler, so `check`, `verify`, `test` and `build` fail with its diagnostic (E0304) and gotgan's hint, which names the nearest unit when one is near (`the nearest unit is ..`).

**Limits.** Paths only: no registry, no fetching, no versions or version selection (the `version` of a dependency is not read). The unit namespace is flat. A package with `bin` has one executable and cannot be depended on. Directories are compared lexically.

## Building and checking gotgan

gotgan is a package (`package.json` here, units in `src/`, the executable `gotgan` with the entry unit `main`). It depends on eight official packages (`glob`, `gzip`, `inflate`, `lexopt`, `semver`, `similar`, `strsim` and `tar`), and `gzip` on `deflate`; `packages/` holds them as `gotgan add` wrote them from their archives (nothing fetches packages yet). To build it the first time:

```
bmb build src/*.bmb packages/*/src/*.bmb -o gotgan
```

Building needs `clang` and `llc`, and proving needs `z3`. After that, `gotgan check`, `gotgan verify` and `gotgan build` work on it like on any package. `scripts/check.sh` builds gotgan with `$BMB build`, runs `check`, `verify --no-cache` and `build` on a copy of it (the executable `gotgan build` makes must be the same bytes), `check`, `verify` and `test` on `tests/fixtures/hex`, the dependency fixtures of `tests/fixtures/deps`, every failing fixture with its expected exit code, `gotgan new` followed by `check`, `verify` and `test` of the new package, the comparison of `scripts/cache_same.sh` on gotgan and the fixtures, and `gotgan fmt` on copies of the dependency fixtures without their indentation:

```
BMB=/path/to/bmb scripts/check.sh
```

## Licence

MIT (see [LICENSE](LICENSE)). `tests/fixtures/hex` is a copy of the `hex` package of `bmb-packages`, a port of the Rust crate `hex`; its `ORIGIN.md` and licence files say where it comes from.
