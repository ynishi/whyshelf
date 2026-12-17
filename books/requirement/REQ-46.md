---
id: "01a221c7-6b1b-7014-bd12-a2c01b6d2e48"
key: "REQ-46"
about: ["interpretation"]
grounds: ["F-95", "F-112", "F-155", "F-163", "F-164"]
issues: ["#231"]
title: "After an upgrade, old shelves and ledgers are still read, an answer changed by whyshelf's own interpretation is told apart from an edit, and an older binary stops before what is newer than it"
---
A project that uses whyshelf for a long time keeps reading the books, documents and ledger every earlier release wrote after it upgrades. When an answer changes because whyshelf's interpretation of a content changed, and not because a person edited it, the answer says so, names whose interpretation changed, and says what to do: review the content and approve it again.

In a team or CI where binaries of several versions meet one ledger, an older binary that meets an approval made under a newer interpretation, or a record of a newer form, neither ignores it nor writes over it: it stops and says which whyshelf to install.

For the developers of whyshelf, a change of interpretation made without raising its version is stopped by a test, and how the versions grow is mechanical, so no release changes an answer in silence.
