---
id: "01a25c6d-81ac-7343-b857-93f6e797a472"
key: "REQ-61"
about: ["artifact"]
grounds: ["F-117"]
issues: ["#315", "#316"]
title: "A document stands on a named part of a file, the sections of a Markdown file first, and an edit of another part does not make it stale; the form of the names and of the declaration is fixed for every format before the first is released, and a format not read yet is refused, never read as another"
---
A link to artifacts may name a part of a file: a section of a Markdown file, by the file and the headings that lead to it. The section is compared as written, and holds the sections under it. An edit of that section, or of a section under it, makes stale the approvals that name it; an edit of another section, or of the text before the first heading, does not; a section that goes away breaks them. Listing, cover, impact and doctor answer such names as they answer those of the other spaces.

The names of the parts of a file are of one form for every format: the file, then a path inside it. The formats kept for later (TOML, JSON, lines of JSON and YAML) are fixed now, with the space each will be read in, the endings of their files and the form of a path inside them, so that reading one later changes no name and no declaration already written. A format kept for later is refused where a project writes it: a declaration that names its space, and a name of a section written with a file of that format, are each refused with an answer that names the format and says it is not read yet. Neither is read as a Markdown file, and neither is told as a space that does not exist.
