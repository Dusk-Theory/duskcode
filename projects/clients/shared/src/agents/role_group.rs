/// Groups related agent roles for the sidebar and desktop agent view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleGroup {
    Engineering,
    Security,
    Testing,
    Infrastructure,
    General,
}

impl RoleGroup {
    /// The order groups are shown in.
    pub const ALL: [RoleGroup; 5] = [
        RoleGroup::Engineering,
        RoleGroup::Security,
        RoleGroup::Testing,
        RoleGroup::Infrastructure,
        RoleGroup::General,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Engineering => "Engineering",
            Self::Security => "Security",
            Self::Testing => "Testing and review",
            Self::Infrastructure => "Infrastructure",
            Self::General => "General",
        }
    }

    /// The first group a word of the role belongs to; security goes first, so
    /// `cloud-security-specialist` is not infrastructure.
    pub fn of(role: &str) -> RoleGroup {
        const WORDS: [(RoleGroup, &[&str]); 4] = [
            (RoleGroup::Security, &["security", "red-team", "appsec"]),
            (RoleGroup::Testing, &["tester", "reviewer", "qa-"]),
            (
                RoleGroup::Infrastructure,
                &[
                    "devops",
                    "sre",
                    "infrastructure",
                    "network",
                    "build-release",
                ],
            ),
            (RoleGroup::Engineering, &["engineer", "architect", "docs"]),
        ];
        WORDS
            .iter()
            .find(|(_, words)| words.iter().any(|word| role.contains(word)))
            .map_or(RoleGroup::General, |(group, _)| *group)
    }
}
