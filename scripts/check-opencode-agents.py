#!/usr/bin/env python3
"""Verify the OpenCode role-agent adapters.

Run from anywhere: python3 scripts/check-opencode-agents.py
Exits non-zero on the first failed assertion.
"""
import fnmatch
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROLES = ("product-owner", "product-designer", "motion-designer", "rust-gtk-engineer", "ux-qa-reviewer")
ALLOWED = {
    "product-owner": {"read", "glob", "grep", "edit", "shell", "websearch", "skill", "question"},
    "product-designer": {"read", "glob", "grep", "edit", "shell", "subagent", "skill", "question", "external_directory"},
    "motion-designer": {"read", "glob", "grep", "edit", "shell", "subagent", "skill", "question", "external_directory"},
    "rust-gtk-engineer": {"read", "glob", "grep", "edit", "shell", "skill", "question"},
    "ux-qa-reviewer": {"read", "glob", "grep", "shell", "skill", "question"},
}
ACTIONS = ("read", "glob", "grep", "edit", "shell", "websearch", "subagent", "skill", "question", "browser", "automation", "external_directory")
QA_ALLOWED_COMMANDS = (
    "cargo check",
    "cargo test --all",
    "cargo clippy --all-targets",
    "cargo fmt --check",
    "git status --short",
    "git diff",
    "git log --oneline",
    "git show HEAD",
    "rg foo",
)
QA_DENIED_COMMANDS = (
    "rm -rf src",
    "git clean -fd",
    "git checkout -- .",
    "git restore .",
    "sed -i s/a/b/ file",
    "cargo test && rm -rf src",
    "cargo clippy --fix",
    "bash -c 'rm -rf src'",
)


def effect(rules, action, resource="*"):
    result = None
    for rule in rules:
        a, r, e = rule["action"], rule["resource"], rule["effect"]
        if (a == "*" or a == action) and (r == "*" or fnmatch.fnmatch(resource, r)):
            result = e
    return result


def main() -> int:
    output = subprocess.check_output(["opencode", "debug", "agents"], text=True, cwd=ROOT)
    agents = {agent["id"]: agent for agent in json.loads(output)}

    for aid, allowed in ALLOWED.items():
        assert aid in agents, f"missing agent {aid}"
        assert agents[aid]["mode"] == "all", f"{aid} mode={agents[aid]['mode']}"
        rules = agents[aid]["permissions"]
        for action in ACTIONS:
            if aid in ("product-designer", "motion-designer") and action == "external_directory":
                continue
            if aid == "ux-qa-reviewer" and action == "shell":
                continue
            want = "allow" if action in allowed else "deny"
            got = effect(rules, action)
            assert got == want, f"{aid} {action}: {got}, want {want}"
        assert effect(rules, "read", "config.env") == "ask", f"{aid} .env read not guarded"
        assert effect(rules, "read", "config.env.example") == "allow", f"{aid} .env.example read not allowed"
        if aid != "ux-qa-reviewer":
            assert effect(rules, "edit", "config.env") == "ask", f"{aid} .env edit not guarded"
            assert effect(rules, "edit", "config.env.example") == "allow", f"{aid} .env.example edit not allowed"

    for aid in ("product-designer", "motion-designer"):
        rules = agents[aid]["permissions"]
        assert effect(rules, "external_directory", "/tmp/render.png") == "allow", f"{aid} /tmp blocked"
        assert effect(rules, "read", "/tmp/render.png") == "allow", f"{aid} /tmp read blocked"
        assert effect(rules, "external_directory", "/etc/passwd") == "deny", f"{aid} /etc not blocked"

    qa = agents["ux-qa-reviewer"]["permissions"]
    for command in QA_ALLOWED_COMMANDS:
        assert effect(qa, "shell", command) == "allow", f"QA shell denied: {command}"
    for command in QA_DENIED_COMMANDS:
        assert effect(qa, "shell", command) == "deny", f"QA shell allowed: {command}"

    print("OK: role agents, env guards, /tmp, and QA read-only shell")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except AssertionError as error:
        print(f"FAIL: {error}", file=sys.stderr)
        sys.exit(1)
