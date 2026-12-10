---
id: "01a2f261-0000-7000-8000-000000000054"
key: "REQ-54"
about: ["ledger", "gate"]
grounds: ["F-106"]
issues: ["#247"]
title: "A change that deletes or rewrites a record of the ledger fails a gate, with the record and the documents it is about named"
---
A change that takes away or rewrites a record of the ledger as it was at the base can be failed by a gate that compares the two revisions, in a CI run on a pull request, with the record and the documents it is about named. A record the change adds does not fail it, so withdrawing an approval with `judge withdraw` passes, and so does a ledger that grows. Where the gate cannot tell whether a record is gone, because a file of the ledger cannot be read, it does not pass. The gate is asked for, as `stale --exit-code` and `impact --exit-code` are, and the answer without it does not change.
