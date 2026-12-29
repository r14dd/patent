#!/usr/bin/env python3
"""How often is `patent` right? `accuracy.py run NAME` saves one JSON per idea in runs/NAME/, `accuracy.py score NAME` reads them."""
import argparse, hashlib, json, os, re, subprocess, sys, time, urllib.request
from fnmatch import fnmatch
from pathlib import Path

HERE = Path(__file__).resolve().parent
SEEN = 50  # what a user sees by default


os.environ.setdefault("SSL_CERT_FILE", "/etc/ssl/cert.pem")  # python.org builds on macOS ship without certificates


def quota():
    with urllib.request.urlopen("https://api.github.com/rate_limit", timeout=20) as r:
        return json.load(r)["resources"]["search"]


def run(ideas, runs, exe, mode):
    """One idea at a time, without a GitHub token: a run needs 3 searches and GitHub allows 10 a minute."""
    runs.mkdir(parents=True, exist_ok=True)
    version = subprocess.run([exe, "--version"], capture_output=True, text=True, check=True).stdout.strip()
    build = {"version": version, "sha256": hashlib.sha256(Path(exe).read_bytes()).hexdigest(), "mode": mode}
    about = runs / "build.txt"
    if about.exists() and json.loads(about.read_text()) != build:
        sys.exit(f"{runs} holds runs of another build or mode: {about.read_text()}")
    about.write_text(json.dumps(build))
    env = {k: v for k, v in os.environ.items() if k not in ("GITHUB_TOKEN", "GH_TOKEN")}
    for n, i in enumerate(ideas, 1):
        out = runs / f"{i['id']}.json"
        if out.exists():
            continue
        while (before := quota())["remaining"] < 6:
            time.sleep(max(2, before["reset"] - time.time() + 1))
        start = time.time()
        cmd = [exe, i["idea"], "--fast", "--json", "--no-cache", "--limit", "1000"]
        if mode == "keyword-only":
            cmd.append("--keyword-only")
        try:
            p = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=300)
        except subprocess.TimeoutExpired:
            p = subprocess.CompletedProcess(cmd, None, "", "no answer in 300 s")
        seconds = round(time.time() - start, 1)
        try:
            after = quota()
        except (OSError, ValueError) as e:  # never lose a finished run over this
            after = str(e)
        rec = {"id": i["id"], "idea": i["idea"], "at": int(start), **build, "seconds": seconds, "exit": p.returncode,
               "github_before": before, "github_after": after, "stderr": p.stderr, "stdout": p.stdout}
        tmp = out.with_suffix(".tmp")
        tmp.write_text(json.dumps(rec, ensure_ascii=False))
        tmp.rename(out)
        print(f"{n}/{len(ideas)} {i['id']} exit {p.returncode} {seconds}s", flush=True)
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


def score(ideas, runs):
    real, none, failed, thin = [], [], [], []
    tally = {}
    for i in ideas:
        rec = json.loads((runs / f"{i['id']}.json").read_text())
        try:
            o = json.loads(rec["stdout"])
        except ValueError:  # the user got no answer, so for a real tool this is a miss
            failed.append(f"{i['id']}: exit {rec['exit']}: {rec['stderr'][-300:]}")
            o = {"verdict": {"level": "no answer", "sources_failed": list(i.get("accept", {})), "sources_checked": []}, "matches": []}
        level, v = o["verdict"]["level"], o["verdict"]
        if (rows := sum(m["source"] == "github" for m in o["matches"])) <= 200:
            thin.append(f"{i['id']} {rows}")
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


    if failed:
        print("\nNo usable output:\n  " + "\n  ".join(failed))
    if thin:
        print("\n200 GitHub results or fewer, so one of its searches may have been refused: " + ", ".join(thin))


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("do", choices=["run", "score"])
    a.add_argument("name", help="folder in runs/, one per build and mode")
    a.add_argument("--ideas", type=Path, default=HERE / "ideas.json")
    a.add_argument("--bin", default=str(HERE.parent / "target/release/patent"))
    a.add_argument("--mode", choices=["fast", "keyword-only"], default="fast")
    a = a.parse_args()
    ideas, runs = json.loads(a.ideas.read_text()), HERE / "runs" / a.name
    run(ideas, runs, a.bin, a.mode) if a.do == "run" else score(ideas, runs)
