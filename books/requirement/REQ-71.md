---
id: "01a27047-c13c-70d0-bfcd-a4105e30b0b6"
key: "REQ-71"
about: ["answer", "change"]
issues: ["#417"]
title: "A change of what a command writes, anywhere in an answer, its help or its standard error, shows in the review of the change, and the checks fail until it is accepted"
---
A change meant to leave the commands as they are has a test that says so for the whole of what each writes, not only for the parts the end-to-end tests assert. A field, an order, a line of a help or a message on standard error that changes shows as a diff in the pull request, and the checks fail until the change is accepted in the same change, so that "nothing else changed" is shown by the repository and run by CI rather than by comparing two builds by hand.
