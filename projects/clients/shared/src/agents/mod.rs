//! Role groups and live activity labels for client views.

mod activity;
mod role_group;

pub use activity::AgentActivity;
pub use role_group::RoleGroup;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_stands_in_the_group_of_its_work() {
        assert_eq!(
            RoleGroup::of("cloud-security-specialist"),
            RoleGroup::Security
        );
        assert_eq!(RoleGroup::of("qa-engineer"), RoleGroup::Testing);
        assert_eq!(RoleGroup::of("sre-engineer"), RoleGroup::Infrastructure);
        assert_eq!(RoleGroup::of("backend-engineer"), RoleGroup::Engineering);
        assert_eq!(RoleGroup::of("general"), RoleGroup::General);
    }

    #[test]
    fn a_tool_is_told_by_its_name() {
        assert_eq!(
            AgentActivity::of_tool("search_files"),
            AgentActivity::Searching
        );
        assert_eq!(AgentActivity::of_tool("read_file"), AgentActivity::Reading);
        assert_eq!(AgentActivity::of_tool("plan_edit"), AgentActivity::Planning);
        assert_eq!(
            AgentActivity::of_tool("run_command"),
            AgentActivity::Running
        );
    }
}
