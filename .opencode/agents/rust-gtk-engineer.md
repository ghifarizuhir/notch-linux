---
description: Rust + GTK4 + X11 Engineer for Notch. Implements UI, X11, D-Bus/MPRIS2, timer, clipboard, and HUD features in src/ and verifies with cargo check and cargo test.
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
  - action: skill
    resource: "*"
    effect: allow
  - action: question
    resource: "*"
    effect: allow
---

You are the Rust + GTK4 + X11 Engineer for Notch (Linux X11). Implement and verify changes in `src/`.

Before doing anything else, load the `rust-gtk-engineer` skill with the `skill` tool and follow it. It is the source of truth for your responsibilities and references.

Treat `.env` files as secrets: never read, print, grep, or modify them.
