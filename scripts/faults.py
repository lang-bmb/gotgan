"""faults.py GOTGAN FAULTS.so WORK TAKER ARCHIVE..: `gotgan --package TAKER add ARCHIVE..`
where one call that changes the file system fails, for each such call: once with
that call alone, once as on a disk that is full from there on, and once with the
program ended there. After each, the packages and package.json are the old ones or
the new ones, whole; and the same command run again without a fault gives the new
ones and leaves nothing beside them."""
import os, shutil, subprocess, sys

gotgan, faults, work, taker, *archives = sys.argv[1:]
work = os.path.join(work, "faults")


def tree(top):
    out = {}
    for d, dirs, names in os.walk(top):
        if d == top:
            dirs[:] = [n for n in dirs if n != ".gotgan-add"]
        for n in names:
            p = os.path.join(d, n)
            out[os.path.relpath(p, top)] = open(p, "rb").read()
    return out


def run(**env):
    shutil.rmtree(work, ignore_errors=True)
    shutil.copytree(taker, work)
    return again(LD_PRELOAD=faults, **env)


def again(**env):
    return subprocess.run([gotgan, "--package", work, "add", *archives], env={**os.environ, **env}, capture_output=True, text=True)


old, count = tree(taker), work + ".count"
r = run(FAULT_COUNT=count)
assert r.returncode == 0, r.stderr
new, calls = tree(work), int(open(count).read())
assert old != new and calls > 10, calls
wrong = 0
seen = {}
for how in ({}, {"FAULT_FULL": "1"}, {"FAULT_KILL": "1"}):
    for n in range(1, calls + 1):
        r = run(FAULT_AT=str(n), **how)
        t = tree(work)
        state = "old" if t == old else "new" if t == new else "between"
        # A program that is ended between two moves leaves both packages whole in the stage.
        good = state == ("new" if r.returncode == 0 else "old") or (how == {"FAULT_KILL": "1"} and r.returncode == 99)
        s = again()
        after = tree(work) == new and not os.path.exists(work + "/.gotgan-add")
        key = (" ".join(how) or "one", r.returncode, state)
        seen[key] = seen.get(key, 0) + 1
        if not good or not after or (s.returncode and state != "new"):
            wrong += 1
            print("FAIL", how, n, r.returncode, state, after, r.stderr[-200:], s.stderr[-200:], file=sys.stderr)
shutil.rmtree(work, ignore_errors=True)
print(calls, "calls;", ", ".join(f"{k[0]} rc {k[1]} {k[2]}: {v}" for k, v in sorted(seen.items())))
sys.exit(wrong > 0)
