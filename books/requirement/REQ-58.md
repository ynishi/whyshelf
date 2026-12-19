---
id: "01a24f0e-5dd5-7710-ad12-b4fd502677c9"
key: "REQ-58"
about: ["release"]
grounds: ["F-114", "F-165", "F-171"]
issues: ["#310", "#442", "#493"]
title: "A release is cut the same way each time and only when a person approves it, and carries the command built for the systems it names"
---
A release is cut by workflows of the repository, the same way each time. A merge publishes nothing: opening the pull request that raises the version, and publishing, each need a person to start a workflow and to approve it, and the person who approves the publishing sees the merge commit of that pull request, the pull request and the version. What goes out is the last commit of that pull request, which its merge commit holds, and no other commit. A release carries the command built for Linux, macOS and Windows, with checksums and an install script. The changelog stays written by hand.
