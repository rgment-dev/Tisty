//! MCP: an agent's door, the hooks and skills around its turns, and git as this computer has it.

pub use crate::{
    agent, agent_context, hook_ran, hook_runs, hook_table, local_git, resuming, session_id,
    skill_runs,
};

pub mod hook_meter {
    pub use crate::hook_meter::{
        Counting, DAYS, Declared, Graded, Marks, Meter, Period, Signal, SignalKind, counted_with,
        mark, marks, measured, measured_with, read, read_with,
    };
}
