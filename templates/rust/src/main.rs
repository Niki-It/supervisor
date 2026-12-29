pub mod agent_block;
pub mod primitives;
mod workflow;

fn main() -> Result<(), String>
{
    workflow::run()
}
