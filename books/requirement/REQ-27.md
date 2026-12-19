---
id: "01a1cad2-34df-74f6-b9c7-64f09ffc1dd4"
key: "REQ-27"
about: ["artifact"]
grounds: ["F-34", "F-38", "F-101", "F-111", "F-156", "F-157", "F-158", "F-159", "F-160", "F-161", "F-162", "F-166", "F-167", "F-168", "F-169", "F-170"]
issues: ["#79"]
title: "A verification can name the very tests that are its evidence"
---
A person can name, as the evidence of a verification, single test functions rather than whole files, so that an edit of another test leaves it fresh, an edit of its own test makes it stale, and a test removed breaks it; reading the tests runs no program of the repository's choosing.
