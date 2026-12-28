---
name: find-existing
description: Check whether a tool already exists before writing it. Use first, before any code, when the user asks to build, make or write a new command line tool, library, plugin, extension or MCP server, however small, or asks whether an idea already exists.
---

# Prior-art search

Search for prior art before writing the first file of a new tool. Finish with either a tool the user can adopt or a named gap that justifies building.

## 1. Search

Search three times, because a tool described in other words is easily missed:

```bash
patent "<the job, in the user's words>" --fast --json --limit 20
patent "<the tagline>" --fast --json --limit 20
patent "<the keywords>" --fast --json --limit 20
```

- **Tagline:** the one-line GitHub description a rival would write for itself. Name the concrete platform, file format, protocol or product it works with, what it does to it, and the form it takes (CLI, terminal UI, VS Code extension, MCP server, agent skill, library).
- **Keywords:** the three bare words any tool for this job is most likely to have in its description, most specific first, no filler. Each needs three letters or more: `patent` ignores shorter ones such as "ui" and rejects a search left with fewer than three.

For "show which folders take up the most space", the tagline is "Terminal UI disk usage analyzer that scans folders and lists the largest" and the keywords are "disk usage analyzer". Leave the project's name and any private details out of all three: the words go to public search APIs.

- The process exits 0 for open, 1 for crowded and 2 for saturated. With JSON on stdout, 1 and 2 are answers, not failures. With none, the search did not run: read the error, reword and repeat it.
- The first run downloads a 90 MB embedding model. Later runs take about ten seconds.
- `patent: command not found`: try `~/.cargo/bin/patent`, where the installer puts it. If that is missing too, tell the user the search needs the `patent` command line tool, show them this command and ask whether to run it:

  ```bash
  curl --proto '=https' --tlsv1.2 -LsSf https://github.com/r14dd/patent/releases/latest/download/patent-installer.sh | sh
  ```

  Run it only after a yes. Then search with `~/.cargo/bin/patent`, because the open shell won't find the short name yet. It works on Macs with Apple silicon, Linux, and Windows in Git Bash. On an Intel Mac, or if it fails, give the user https://github.com/r14dd/patent#install and ask whether to go on without the search.

## 2. Judge the matches

The verdict only counts similar descriptions, so the matches are the evidence. Read the names and descriptions of all 60, and shortlist those that do the same job for the same kind of user.

Add any well-known tool you already know of, since the search can miss it.

Open the README of the best one to three candidates and check them against what the user needs. This step is done when each candidate has a one-line reason it fits or falls short.

## 3. Report, then stop

- **A candidate fits:** give its name, link, install command and what it lacks, recommend using it, and ask whether to use it or build anyway.
- **Close but short:** name the exact gap, and offer to extend or wrap the candidate before offering a new build.
- **Nothing close:** say that nothing close turned up, list `sources_checked` and any `sources_failed`, then start building.

If the user has already chosen to build, for learning or for fun, mention the closest match in one line and build.
