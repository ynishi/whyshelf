---
id: "01a2f248-0000-7000-8000-000000000052"
key: "REQ-52"
about: ["gate"]
grounds: ["F-104"]
issues: ["#248"]
title: "What the gate reads is what a clone of the project has: a declaration or a ledger the version control leaves out fails check"
---
check fails when the version control leaves out of a clone the declaration of the books or the ledger: by a rule of its own (an ignore file of the work tree, of the repository, or of the person's settings), or because the part is behind a symbolic link a clone cannot follow. It names each part, the paths asked, and the rule with its file and line or the link, and says how to mend it. It is asked only inside a repository (REQ-11): a project outside one, or where no version control can be run, is not asked and passes as before. A record neither left out nor committed yet (between judge and the commit) is no fault, and a committed record is never left out. A version control that is there and cannot read the repository fails the run; it never passes. init says, before it writes, which files to commit, where the records go, and whether the version control leaves any of it out.
