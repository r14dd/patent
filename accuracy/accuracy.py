#!/usr/bin/env python3
"""How often is `patent` right? `accuracy.py run` saves one JSON per idea in runs/, `accuracy.py score` reads them."""
import json, os, re, subprocess, sys, time, urllib.request
from fnmatch import fnmatch
from pathlib import Path

HERE = Path(__file__).resolve().parent
RUNS = HERE / "runs"
IDEAS = json.loads((HERE / "ideas.json").read_text())
SEEN = 50  # what a user sees by default


os.environ.setdefault("SSL_CERT_FILE", "/etc/ssl/cert.pem")  # python.org builds on macOS ship without certificates


def quota():
    with urllib.request.urlopen("https://api.github.com/rate_limit", timeout=20) as r:
        return json.load(r)["resources"]["search"]


def run():
    """One idea at a time, without a GitHub token: a run needs 3 searches and GitHub allows 10 a minute."""
    RUNS.mkdir(exist_ok=True)
    env = {k: v for k, v in os.environ.items() if k not in ("GITHUB_TOKEN", "GH_TOKEN")}
    exe = str(HERE.parent / "target/release/patent")
    for n, i in enumerate(IDEAS, 1):
        out = RUNS / f"{i['id']}.json"
        if out.exists():
            continue
        while (before := quota())["remaining"] < 6:
            time.sleep(max(2, before["reset"] - time.time() + 1))
        start = time.time()
        p = subprocess.run([exe, i["idea"], "--fast", "--json", "--no-cache", "--limit", "1000"],
                           env=env, capture_output=True, text=True, timeout=300)
        seconds = round(time.time() - start, 1)
        try:
            after = quota()
        except (OSError, ValueError) as e:  # never lose a finished run over this
            after = str(e)
        rec = {"id": i["id"], "idea": i["idea"], "at": int(start), "seconds": seconds, "exit": p.returncode,
               "github_before": before, "github_after": after, "stderr": p.stderr, "stdout": p.stdout}
        tmp = out.with_suffix(".tmp")
        tmp.write_text(json.dumps(rec, ensure_ascii=False))
        tmp.rename(out)
        print(f"{n}/{len(IDEAS)} {i['id']} exit {p.returncode} {seconds}s", flush=True)
        time.sleep(max(0, 20 - (time.time() - start)))


def norm(url):
    return re.sub(r"^https?://(www\.)?|(\.git)?/*$", "", url.strip().lower())


def listing(m):
    """The id a result has in its own source, in the form ideas.json uses."""
    s, u, name = m["source"], norm(m["url"]), m["name"].lower()
    if s == "hacker-news":
        return u.split("id=")[-1]
    if s == "vscode-marketplace":
        return u.split("itemname=")[-1]
    if s == "go":
        return u.removeprefix("pkg.go.dev/")
    if s == "artifact-hub":
        return "/".join(u.split("/")[-2:])
    if s == "docker-hub":
        return u.removeprefix("hub.docker.com/r/")
    if s == "jetbrains":
        return u.split("/")[-1]
    return re.sub(r" \(v.*\)$", "", name)  # Nixpkgs adds the version to the name


def hit(i, m):
    """Is this result the tool? A link to its own repo counts from any source."""
    pats = i["accept"].get(m["source"], [])
    lid = listing(m)
    if any(fnmatch(lid, p.lower()) or (m["source"] == "go" and lid.startswith(p.lower() + "/")) for p in pats):
        return True
    return norm(m["url"]) in ["github.com/" + r.lower() for r in i["accept"].get("github", [])]


def score():
    real, none = [], []
    tally = {}
    for i in IDEAS:
        rec = json.loads((RUNS / f"{i['id']}.json").read_text())
        try:
            o = json.loads(rec["stdout"])
        except ValueError:
            sys.exit(f"{i['id']}: no usable output, exit {rec['exit']}: {rec['stderr'][-300:]}")
        level, v = o["verdict"]["level"], o["verdict"]
        if not i["exists"]:
            none.append((i, level, o["matches"][:1]))
            continue
        ranks = {}
        for r, m in enumerate(o["matches"], 1):
            if hit(i, m):
                ranks.setdefault(m["source"], r)
        best = min(ranks.values(), default=None)
        per = {}
        for s in i["accept"]:
            if s in ranks:
                per[s] = "found" if ranks[s] <= 10 else "ranked low"
            elif s in v["sources_failed"]:
                per[s] = "not reached"
            elif s not in v["sources_checked"]:
                per[s] = "not selected"
            elif s in ("homebrew", "nixpkgs") and any(norm(m["url"]).startswith("github.com/") and hit(i, m) for m in o["matches"]):
                per[s] = "merged, can't tell"  # these link to the repo, and the same link from GitHub hides them
            else:
                per[s] = "searched, missed"
            tally.setdefault(s, {}).setdefault(per[s], []).append(i["id"])
        real.append((i, level, best, per))

    n = len(real)
    for i, level, best, per in real:
        print(f"{i['id']:30} rank {best or '-':>4}  {level:9} home {i['home']}: {per[i['home']]:18} "
              + ", ".join(f"{s}: {x}" for s, x in per.items() if s != i["home"]))
    print()
    for label, cut in (("top 10", 10), (f"top {SEEN}", SEEN), ("anywhere", 10**9)):
        print(f"found in {label:9} {sum(1 for r in real if r[2] and r[2] <= cut)}/{n}")
    print(f'said "Open" though the tool exists: {sum(1 for r in real if r[1] == "open")}/{n}')
    print("\nNo prior art:")
    for i, level, top in none:
        print(f"  {i['id']:20} {level:9} top match: {top[0]['name'] if top else '-'} ({top[0]['similarity']:.2f})" if top
              else f"  {i['id']:20} {level}")
    print("\nPer source (tools listed there):")
    for s, d in sorted(tally.items()):
        print(f"  {s}: " + "; ".join(f"{k} {len(x)} ({', '.join(x)})" for k, x in d.items()))


if __name__ == "__main__":
    {"run": run, "score": score}[sys.argv[1]]()
