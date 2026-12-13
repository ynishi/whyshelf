---
id: "01a1c55d-e310-703a-82cc-fecc69ebdc07"
key: "DEC-34"
about: ["authority"]
issues: ["#30", "#351"]
rejected: ["Name the actor in a committed file: anyone could write a judgement in another person's name"]
replaces: ["DEC-21"]
rustdoc: ["whyshelf_infra::shelf::system::ProjectActor", "whyshelf_core::domain::actor::Actor", "whyshelf_infra::shelf::system::DeclaredNames"]
serves: ["REQ-9"]
title: "The actor is never read from a committed file"
---
Who judges is the actor given on the command line, else the environment variable WHYSHELF_ACTOR, else the user.name Git gives in the project; a variable that is blank or not text counts as not set, and for a variable that is no UTF-8 text one line on standard error says so when the run starts. No name is read from a file of the project, and with no name the judgement is refused. A committed file may say which identity of the version control may commit a record under which name (DEC-138): it chooses the actor of no record, and its own change passes only by the keepers its base names.
