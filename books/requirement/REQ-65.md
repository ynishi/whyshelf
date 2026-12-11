---
id: "01a264dc-a04d-7053-a4a4-f3226a6a4c65"
key: "REQ-65"
about: ["release"]
grounds: ["F-124"]
issues: ["#369"]
title: "The command is installed by the name of the crate users depend on, a library user does not build the command's own dependencies, and the documentation is built in one run"
---
The command is installed under the name of the crate that holds the library and the manual. A library user who asks for the core alone, or for the core and the adapters, does not build the dependencies only the command needs. The documentation of the workspace is built in one run, with no page of the command written over the page of the library.
