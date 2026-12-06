//! Collection-specific curation. All mutations run on the registry FIFO lane.

mod file;
mod recency;
mod store;
mod target;

pub(crate) use store::{ShowWorkspaceStore, MAX_WORKSPACES};
pub(crate) use target::{RegistryTarget, WorkspaceKey};

#[cfg(test)]
mod tests;
