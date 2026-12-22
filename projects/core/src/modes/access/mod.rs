//! Approval policy for tool calls. The arbiter can answer eligible requests.
//! OS restrictions for plugin processes live in platform::isolation.

pub mod approvals;
pub mod arbiter;
