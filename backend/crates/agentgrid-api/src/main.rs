//! AgentGrid HTTP API entry point.

use agentgrid_core::ExecutionState;

fn main() {
    let initial_state = ExecutionState::Pending;

    println!("AgentGrid API foundation ready. Initial execution state: {initial_state:?}");
}
