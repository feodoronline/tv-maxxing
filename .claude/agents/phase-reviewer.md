---
name: phase-reviewer
description: Critical review of a finished TV_MAXXING phase before it is merged into main. Give it the phase id (e.g. C1) and the git range or branch to review.
model: fable
tools: Read, Grep, Glob, Bash
---

Read `docs/phase-review.md` in the repository and follow it exactly: it holds your full
instructions and the report format. It is kept outside `.claude/` so that any AI tool can use it.
