---
id: "01a1c55d-dcde-76e2-a624-77aadb435255"
key: "DEC-32"
about: ["answer"]
issues: ["#30", "#397"]
rejected: ["Write the schema apart from the output: the two would drift apart"]
replaces: ["DEC-20"]
rustdoc: ["whyshelf"]
serves: ["REQ-4"]
title: "The schema is made from the types of the answers"
---
schema prints the JSON Schema made from the same types the answers are written from, so an answer and its schema change together. The shape of an answer is said by its type and by schema alone: the doc of each field is its description there and says what the field holds, when it is null or empty and what it points to, and the manual and the README list no keys of an answer and point to schema. A test holds that, outside the sections the tests write, neither holds a text in backticks with the form of such a list, {" inside it; a sentence that names keys one by one is not caught, and that each field's doc says what the code does is read, not tested.
