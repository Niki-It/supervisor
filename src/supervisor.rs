use std::collections::HashMap;
use std::path::PathBuf;

use crate::process::{Instance, InstanceId};
use crate::project::{Project, ProjectId};

pub struct Config
{
    pub templates_dir: PathBuf,
    pub workflows_dir: PathBuf,
    pub instances_dir: PathBuf,
}

pub struct Supervisor
{
    pub config: Config,
    pub projects: HashMap<ProjectId, Project>,
    pub instances: HashMap<InstanceId, Instance>,
}
