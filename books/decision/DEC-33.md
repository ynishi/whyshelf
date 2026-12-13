---
id: "01a1c55d-dfd2-7125-a8b3-7f3af22d2fce"
key: "DEC-33"
about: ["answer"]
issues: ["#30", "#346", "#347", "#350", "#390", "#394"]
rejected: ["A catch-all class: an error added later would take it without anyone choosing"]
replaces: ["DEC-20"]
rustdoc: ["whyshelf", "whyshelf_core::app::shelf::ErrorClass", "whyshelf_core::app::shelf::ShelfError::class"]
serves: ["REQ-4"]
title: "Four exit statuses over three classes of error"
---
The exit status is 0 answered, 1 when an answer does not pass what it was asked (which answers can, and when, the field of each says, as below) or when the model refused a judgement, 2 a wrong request and 3 a failed run, which is also the status of every command, check included, whose answer in JSON, when it is no error, cannot be written to standard output. Every error belongs to one of three classes (request, refused, failed), with no catch-all, so an error added without a class does not build. An error the command line answers carries its class, and the status of the command that answers it is made from that class by the one function that writes the error (respond::error), whether or not the error could be written; no caller sets a status of its own, and a call of that function left as a statement, its status unused, is warned of (it is must_use), which the checks deny. A command whose answer may not pass what was asked says whether it does in one field of that answer (the answer of gate holds how the gate ends in a field it does not print, which the outcome it prints follows; that of impact --within --exit-code holds whether its gate passes beside the answer it prints, both made from the one gate), and its status is made from that field by the one function that prints the answer (respond::gated), when a flag makes the verdict count (--exit-code, or --check of fmt) and always for the commands that have no such flag. gate takes its status from its report, not from the errors its parts hold. The manual states which answer and which class end with which status once, in a table a test writes from the code (DEC-169).
