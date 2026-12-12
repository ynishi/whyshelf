---
id: "01a26bcd-6a00-7404-bd9a-bc582c07764f"
key: "REQ-70"
about: ["change"]
grounds: ["F-132"]
issues: ["#402"]
title: "A contributor who works through a coding agent can tell from the repository when the agent may push, open a pull request and merge, and nothing goes up or lands by a way that skips a check"
---
A contributor who works through a coding agent can tell, from the repository alone, when the agent may push a branch, open its pull request and merge it, and what must hold before each. The rule names the checks, so that a setup can enforce them. It is drawn by what holds, not by who types the command: where every check holds, the change does not wait for a person, and where one does not, nothing is written to the remote. A change does not go up or land by a way that skips a check, as far as a rule in prose and a setup that enforces it can say; what they cannot say is stated as a limit beside the rule.

An approval an agent wrote for a person says that an agent ran it. A person's objection on a pull request is not lifted by an act of the agent. The rules on releases and on the repository's settings are not loosened by this.
