---
name: patent
description: Check whether a tool already exists before writing it. Use first, before any code, when the user asks to build, make or write a new command line tool, library, plugin, extension or MCP server, however small, or asks whether an idea already exists.
---

# Prior-art search

Search for prior art before writing the first file of a new tool. Finish with either a tool the user can adopt or a named gap that justifies building.

## 1. Search

Search twice, because a tool described in other words is easily missed:

```bash
patent "<the job, in the user's words>" --fast --json --limit 20
patent "<the category, in the words a rival's README would open with>" --fast --json --limit 20
```

For "show which folders take up the most space", the second is "disk usage analyzer with a terminal interface". Leave the project's name and any private details out of both: the words go to public search APIs.

- The process exits 0 for open, 1 for crowded and 2 for saturated. With JSON on stdout, 1 and 2 are answers, not failures.
- The first run downloads a 90 MB embedding model. Later runs take about ten seconds.
- `patent: command not found`: ask the user to install it, with the command for their system from https://github.com/r14dd/patent#install.

## 2. Judge the matches

The verdict only counts similar descriptions, so the matches are the evidence. Read the names and descriptions of all 40, and shortlist those that do the same job for the same kind of user.

Add any well-known tool you already know of, since the search can miss it.

Open the README of the best one to three candidates and check them against what the user needs. This step is done when each candidate has a one-line reason it fits or falls short.

## 3. Report, then stop

- **A candidate fits:** give its name, link, install command and what it lacks, recommend using it, and ask whether to use it or build anyway.
- **Close but short:** name the exact gap, and offer to extend or wrap the candidate before offering a new build.
- **Nothing close:** say that nothing close turned up, list `sources_checked` and any `sources_failed`, then start building.

If the user has already chosen to build, for learning or for fun, mention the closest match in one line and build.
