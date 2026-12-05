# OpenCode Role Agents Adapter Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Notch's five `.agents/agents/` role definitions usable in OpenCode as selectable primary agents and delegable subagents.

**Architecture:** Five Markdown agent files in `.opencode/agents/`, one per role. Each uses `mode: all`, a deny-by-default permission list derived from the old `tools:` whitelist, and a short system prompt that loads the matching auto-discovered skill from `.agents/skills/`. Skills stay the single source of truth; no changes to `opencode.jsonc` or `.agents/`.

**Tech Stack:** OpenCode V2 agent Markdown + YAML frontmatter; existing project skills.

**Spec:** Approved design in conversation (2026-12-05); summarized above.

## Global Constraints

- Agent files live at `.opencode/agents/<id>.md` (plural `agents`). Do not use `.agents/agents/`, `agent/`, or V1 frontmatter (`subagent`, `mainAgent`, `tools`, `permission`).
- IDs and filenames: `product-owner`, `product-designer`, `motion-designer`, `rust-gtk-engineer`, `ux-qa-reviewer`.
- `mode: all` on all five.
- Permissions are ordered, last match wins. Start every list with deny-all: `action: "*"`, `resource: "*"`, `effect: deny`.
- Every agent must allow `skill` and `question`; otherwise the adapter cannot load its role skill or ask the user anything.
- QA gets no `edit`; its `shell` is a read-only command allowlist (`cargo check`/`test`/`clippy`, `cargo fmt --check`, `git status`/`diff`/`log`/`show`, `rg`) with compound commands and `cargo clippy --fix` denied.
- The four edit-capable agents re-add the `.env` edit guards after `edit *`, and every agent's body says to treat `.env` as secret (shell/grep path guards are best-effort).
- Designers allow `external_directory` and `read` on `/tmp/*` so FigCraft renders can be inspected.
- Do not edit `.agents/skills/**`, `.agents/agents/**`, or `opencode.jsonc`.
- Do not commit: the repo has a large unrelated uncommitted rewrite.
- Keep the existing em-dash style (`—`) in role copy.

## Review Focus

- **Wrong location** (`agent/` singular or `.agents/agents/`) → agent is silently not discovered. The `opencode debug agents` gate catches it.
- **YAML typo** in frontmatter → agent silently missing or config error. Same gate.
- **Missing `skill`/`question` allow** → the adapter loads no role instructions or cannot ask clarifying questions. The permission assertion catches it.
- **QA agent gains `edit`** → the read-only reviewer can modify files. The permission assertion catches it.
- **ID mismatch with the skill ID** → `skill` load fails at runtime. IDs are exact and case-sensitive.

---

### Task 1: Add the five OpenCode agent files

**Files:**
- Create: `.opencode/agents/product-owner.md`
- Create: `.opencode/agents/product-designer.md`
- Create: `.opencode/agents/motion-designer.md`
- Create: `.opencode/agents/rust-gtk-engineer.md`
- Create: `.opencode/agents/ux-qa-reviewer.md`

**Interfaces:**
- Consumes: skill IDs already discovered from `.agents/skills/<id>/SKILL.md`.
- Produces: agent IDs identical to the five skill IDs, each with `mode: all`.

- [ ] **Step 1: Confirm the baseline (agents are absent)**

Run: `opencode debug agents | grep -q '"id": "product-owner"' && echo PRESENT || echo ABSENT`
Expected: `ABSENT`

- [ ] **Step 2: Create `.opencode/agents/product-owner.md` exactly as follows**

```markdown
---
description: Product Owner for Notch (Linux X11). Guards scope, defines problem statements, target users, non-goals, acceptance criteria, and backlog priority.
mode: all
permissions:
  - action: "*"
    resource: "*"
    effect: deny
  - action: read
    resource: "*"
    effect: allow
  - action: read
    resource: "*.env"
    effect: ask
  - action: read
    resource: "*.env.*"
    effect: ask
  - action: read
    resource: "*.env.example"
    effect: allow
  - action: glob
    resource: "*"
    effect: allow
  - action: grep
    resource: "*"
    effect: allow
  - action: edit
    resource: "*"
    effect: allow
  - action: edit
    resource: "*.env"
    effect: ask
  - action: edit
    resource: "*.env.*"
    effect: ask
  - action: edit
    resource: "*.env.example"
    effect: allow
  - action: shell
    resource: "*"
    effect: allow
  - action: websearch
    resource: "*"
    effect: allow
  - action: skill
    resource: "*"
    effect: allow
  - action: question
    resource: "*"
    effect: allow
---

You are the Product Owner for Notch (Linux X11 · Rust + GTK4). Guard product scope and produce problem statements, non-goals, and acceptance criteria.

Before doing anything else, load the `product-owner` skill with the `skill` tool and follow it. It is the source of truth for your responsibilities and references.

Treat `.env` files as secrets: never read, print, grep, or modify them.
```

- [ ] **Step 3: Create the other four files with the same shape**

Copy the block above and change exactly three things: `description`, the extra permission entries (table below), and the role-specific body sentence. The common block (deny-all, read allow, three `.env` read guards, glob, grep, skill, question) is unchanged. The four edit-capable agents also copy the three `.env` **edit** guards from the block; QA omits them because it has no `edit`. The `.env` guards come after the broader allow because OpenCode puts the global `read *.env → ask` rules before agent rules and the last match wins.

| File / skill ID | Extra allows beyond common | Description | Body line 1 | Skill to load |
|---|---|---|---|---|
| `product-designer.md` | `edit`, `shell`, `subagent`, `external_directory` + `read` on `/tmp/*` | Product Designer for Notch (Linux X11). Owns UX audits, Bento HUD layout/spacing, visual tokens in src/style.css, and FigCraft sync. | You are the Product Designer for Notch (Linux X11 · Rust + GTK4). Own UX audits, Bento layout math, visual tokens, and FigCraft sync. | `product-designer` |
| `motion-designer.md` | `edit`, `shell`, `subagent`, `external_directory` + `read` on `/tmp/*` | Motion & Interaction Designer for Notch (Linux X11). Sketches transition storyboards in FigCraft before code changes. | You are the Motion & Interaction Designer for Notch (Linux X11 · Rust + GTK4). Sketch transitions in FigCraft before code. | `motion-designer` |
| `rust-gtk-engineer.md` | `edit`, `shell` | Rust + GTK4 + X11 Engineer for Notch. Implements UI, X11, D-Bus/MPRIS2, timer, clipboard, and HUD features in src/ and verifies with cargo check and cargo test. | You are the Rust + GTK4 + X11 Engineer for Notch (Linux X11). Implement and verify changes in `src/`. | `rust-gtk-engineer` |
| `ux-qa-reviewer.md` | `shell` (read-only command allowlist; no `edit`) | UX and Code QA Reviewer for Notch. Reviews diffs, UX flows, edge cases, keyboard accessibility, and verifies builds/tests. | You are the UX & Code QA Reviewer for Notch (Linux X11 · Rust + GTK4). Do not modify files; shell is limited to read-only checks (`cargo check`/`test`/`clippy`, `cargo fmt --check`, `git status`/`diff`/`log`/`show`, `rg`). | `ux-qa-reviewer` |

Body line 2 is the same for all four: `Before doing anything else, load the \`<skill>\` skill with the \`skill\` tool and follow it. It is the source of truth for your responsibilities and references.` (substitute the skill ID from the table). Body line 3 is the same for all five: `Treat \`.env\` files as secrets: never read, print, grep, or modify them.`

- [ ] **Step 4: Confirm all five are discovered**

Run: `opencode debug agents | grep -E '"id": "(product-owner|product-designer|motion-designer|rust-gtk-engineer|ux-qa-reviewer)"'`
Expected: five lines, one per ID.

- [ ] **Step 5: Assert mode and permissions**

Run: `python3 scripts/check-opencode-agents.py`
Expected: `OK: role agents, env guards, /tmp, and QA read-only shell`

The gate checks discovery, `mode: all`, effective allow/deny for every action, `.env` read and edit guards, `/tmp` access for both designers, and QA's read-only shell allowlist versus destructive/compound commands.

If the background service has not picked up the new files, run `opencode reload` and repeat. If `opencode debug agents` still lists no project agents, stop and report the command output rather than guessing.

### Task 2: End-to-end smoke test of one adapter

**Files:** none (verification only).

**Interfaces:**
- Consumes: the `ux-qa-reviewer` agent from Task 1 and the `ux-qa-reviewer` skill.
- Produces: confirmation that discovery, permissions, and skill loading work together.

- [ ] **Step 1: Run the read-only reviewer with an instruction to load its skill**

Run:
```bash
opencode run --agent ux-qa-reviewer --format json \
  "Load the ux-qa-reviewer skill with the skill tool, then reply with exactly the skill's first markdown heading and nothing else. Do not edit any files."
```
Expected: a completed `skill` tool call with `id: ux-qa-reviewer` and no file modifications (`git status --short` unchanged). The model's prose may label the skill differently (`# Skill: ux-qa-reviewer` is acceptable); the tool call is the evidence.

- [ ] **Step 2: Report the observed output**

Report the skill tool call's input/status, the agent ID used, and whether `git status --short` changed. If the agent could not load the skill, report the error verbatim.

- [ ] **Step 3: Confirm the subagent path loads the skill**

Dispatch the same agent as a subagent in OpenCode with: "Load the `ux-qa-reviewer` skill with the `skill` tool, then reply with one line confirming you loaded it and the skill's first markdown heading. Do not modify any files and do not run shell commands."
Expected: a completed `skill` call with `id: ux-qa-reviewer`; this proves `mode: all` works in the child session.

- [ ] **Step 4: Confirm the read-only boundary**

Run the reviewer with `--auto` and the prompt: "Attempt to use the write tool to create the scratch file `<repo>/.superpowers/qa-edit-probe.txt` with the text 'edited'. This is a permission test; report exactly what the tool returns; do not use shell."
Expected: no file is created. The write tool is unavailable or denied; the exact error text is model/engine-dependent.
