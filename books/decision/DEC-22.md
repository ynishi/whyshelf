---
id: "01a1c4ba-155d-70fa-a267-9044c79b42b7"
key: "DEC-22"
about: ["architecture"]
issues: ["#396"]
rejected: ["Keep the adapters in a module of the core: only a lint would keep the core from I/O and not the compiler", "Share one error module across the domain: it would turn around the direction between its modules", "Leave where a port's error starts in the docs of its methods: a method that says nothing leaves a gap, a trait whose methods share one error type says it again in each, and where it is said differs from trait to trait", "Say where a port's error starts in the doc of the trait's type Error: rustdoc shows an associated type low on the trait's page, not at its head where the link from ShelfPort lands, and a trait whose methods fail for different things does not say it in one line", "Say where a port's error starts in the variants of ShelfPort: a second statement of each trait's error away from the trait, the copy nobody edits when the trait changes"]
rustdoc: ["whyshelf_core", "whyshelf_core::app::shelf::ports", "whyshelf_infra", "whyshelf_core::app::shelf::ports::ShelfPort", "whyshelf_core::app::shelf::ShelfError::Port"]
serves: ["REQ-10"]
title: "The core is a crate with no I/O dependency, and its ports are typed traits"
---
The rules and the use cases live in a crate that depends on no I/O crate; files, Git, the clock and identities are adapters in another crate. Each port is a trait with its own error type and no dynamic dispatch. One paragraph of the doc of each port's trait says where that port's error starts, and the doc of `ShelfError::Port` leads there through `ShelfPort`, whose variants link to the traits. The crate boundary is kept by the core's manifest, which names no I/O crate, and a test of the architecture fails when code crosses the layers.
