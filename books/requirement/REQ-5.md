---
id: "01a1c332-3988-7cda-b185-14a038a1dfdf"
key: "REQ-5"
about: ["reading", "architecture"]
grounds: ["F-1", "F-45", "F-46", "F-129"]
title: "Commands that only answer write nothing"
---
Only `judge` (one new record per decision), `new` (new documents, one or many in a run, never over an existing file), `init` (the declaration, its other files and the documents of a template, never over an existing file), `fmt` (a document's file rewritten in the one form, never what it reads as) and `rekey` (the document given a new key in a new file, the files of the documents whose links mean it written over, and its old file removed) write. Every other command only reads, and creates no file or directory.
