//! The closed sets of the guide: its topics ([`GuideTopic`]) and the commands it
//! gives ([`GuideCommand`]). The text of each topic and its marks are in `guide`;
//! each command is made by the builder of its verb in `next`
//! ([`guide_command`](super::next::guide_command)).

use clap::ValueEnum;

/// A topic of the guide: a closed set, each with its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub enum GuideTopic {
    /// Start a project, check it and approve its first documents.
    #[default]
    Start,
    /// Bring a project that already exists onto a shelf.
    Adopt,
    /// Write a document, link it, check it and approve it.
    Write,
    /// Before a change: what it reaches, and whether it stays inside.
    BeforeChange,
    /// After a change: what each command of stale does, and costs later.
    AfterChange,
    /// A change that makes many approvals stale.
    Wide,
    /// Test functions under cases, files under tests, and moving between them.
    Tests,
    /// Who may commit a record under which name, as the gate checks it.
    Commits,
    /// A section for a project's own guide for contributors.
    Project,
}

impl GuideTopic {
    /// Its name, as the command line reads it (`after-change`).
    pub fn name(self) -> String {
        self.to_possible_value()
            .map(|value| value.get_name().to_owned())
            .unwrap_or_default()
    }

    /// What it is, as `--help` says it.
    pub(super) fn about(self) -> String {
        self.to_possible_value()
            .and_then(|value| value.get_help().map(ToString::to_string))
            .unwrap_or_default()
    }
}

/// Declares [`GuideCommand`] and the list of its commands with no topic
/// (`GuideCommand::FIXED`) from one list: a command is written once, in the call
/// below, and is in the list by being in the enum, so none can be left out of
/// [`GuideCommand::all`].
macro_rules! guide_commands {
    ($($(#[$doc:meta])* $variant:ident,)*) => {
        /// A command the guide gives: a closed set, each made by the builder of its
        /// verb ([`guide_command`](super::next::guide_command)), and each written in
        /// a text of the guide as a mark.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum GuideCommand {
            $($(#[$doc])* $variant,)*
            /// `guide <topic>`.
            Guide(GuideTopic),
        }

        impl GuideCommand {
            /// Every command but `guide <topic>`, in the order declared.
            const FIXED: &'static [Self] = &[$(Self::$variant,)*];
        }
    };
}

guide_commands! {
    /// `init --template sample`.
    InitSample,
    /// `check`.
    Check,
    /// `map`.
    Map,
    /// `status`.
    Status,
    /// `trace <doc>`.
    Trace,
    /// `get <doc>`.
    Get,
    /// `new <book> --title <title>`.
    NewTitle,
    /// `new --from <file>`.
    NewFrom,
    /// `judge approve <doc> --reason ...`.
    Approve,
    /// `judge approve --pending <doc> --reason ...`.
    ApprovePending,
    /// `reach <doc>`.
    Reach,
    /// `impact --since <rev> --within <doc>`.
    ImpactWithin,
    /// `stale`.
    Stale,
    /// `stale --exit-code`.
    StaleExitCode,
    /// `diff <doc>`.
    Diff,
    /// `judge same <doc> --reason ...`.
    Same,
    /// `judge same --artifact <file> --reason ...`.
    SameArtifact,
    /// `moves`.
    Moves,
    /// `judge moved <file> <new name> --reason ...`.
    Moved,
    /// `judge approve <doc> --until <time> --reason ...`.
    ApproveUntil,
    /// `judge approve --stale --reason ...`.
    ApproveStale,
    /// `units`.
    Units,
    /// `stats`.
    Stats,
    /// `cover`.
    Cover,
    /// `judge amend <doc> --reason ...`.
    Amend,
    /// `judge approve --amendment <amendment> <doc> --reason ...`.
    ApproveWithin,
    /// `amendments`.
    Amendments,
    /// `gate --since <rev>`.
    Gate,
}

impl GuideCommand {
    /// Every command, each topic of the guide among them: those the declaration
    /// lists, then `guide <topic>` of every topic.
    pub(super) fn all() -> Vec<Self> {
        Self::FIXED
            .iter()
            .copied()
            .chain(GuideTopic::value_variants().iter().map(|t| Self::Guide(*t)))
            .collect()
    }
}
