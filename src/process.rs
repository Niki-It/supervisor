use std::path::PathBuf;
use std::process::{Child, ExitStatus};

use crate::project::ProjectId;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstanceId(pub String);

pub struct Instance
{
    pub id: InstanceId,
    pub project_id: ProjectId,
    pub directory: PathBuf,
    pub state: InstanceState,
}

pub enum InstanceState
{
    Starting,
    Running(Child),
    Exited(ExitStatus),
    Failed { message: String },
}
