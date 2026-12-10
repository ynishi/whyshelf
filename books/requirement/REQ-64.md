---
id: "01a25f1a-5355-709b-85e4-5de04e9dc4ec"
key: "REQ-64"
about: ["gate", "site"]
grounds: ["F-120"]
issues: ["#340"]
title: "A fresh machine gets, with one command, every tool the checks run, at versions declared once, and is told what is missing before a check starts"
---
The tools the checks and the site's recipes run besides the Rust toolchain, and their versions, are declared once in the repository. One command on Linux or macOS installs them; a recipe installs nothing. CI installs from the same declaration, so no tool's version is written twice. Before a recipe that needs a tool starts, and before `just pre-push` runs its gates, a check names each tool that is not installed at the declared version and says how to install it. The Rust toolchain stays in the file rustup reads; the release workflows are outside this.
