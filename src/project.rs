use std::path::PathBuf;

use crate::languages::Language;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProjectId(pub String);

pub struct ProjectMetadata
{
    pub id: ProjectId,
    pub language: Language,
}

pub struct Project
{
    pub metadata: ProjectMetadata,
    pub directory: PathBuf,
    pub build: BuildState,
}

pub enum BuildState
{
    Unbuilt,
    Building,
    Ready { executable: PathBuf },
    Failed { diagnostics: String },
}
