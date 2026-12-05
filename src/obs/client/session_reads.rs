//! Session catalog reads: version, scenes, profiles and collections.

use crate::domain::connection::obs_lists::{
    CollectionList, CollectionName, ProfileList, ProfileName,
};
use crate::domain::connection::server_info::ConnectionInfo;
use crate::domain::program::scene::SceneInventory;
use crate::infra::error::AppError;

use crate::obs::mapper;

use super::super::error::from_gate;

#[cfg(test)]
use crate::domain::program::command::ProgramCommand;

impl super::ObsClient {
    pub async fn get_version(&self) -> Result<ConnectionInfo, AppError> {
        self.request(self.inner.general().version())
            .await
            .map(|v| mapper::map_version(&v, self.endpoint.clone(), self.connection_id.clone()))
            .map_err(|error| from_gate("GetVersion", error))
    }

    pub async fn get_scene_inventory(&self) -> Result<SceneInventory, AppError> {
        self.request(self.inner.scenes().list())
            .await
            .map(mapper::map_scenes)
            .map_err(|error| from_gate("GetSceneList", error))
    }

    #[cfg(test)]
    pub async fn set_current_program_scene(&self, name: &str) -> Result<(), AppError> {
        self.execute_control(&ProgramCommand::SetProgram(name.into()).into())
            .await
    }

    pub async fn get_profiles(&self) -> Result<ProfileList, AppError> {
        self.request(self.inner.profiles().list())
            .await
            .map(|reply| ProfileList::reported(reply.profiles, reply.current))
            .map_err(|error| from_gate("GetProfileList", error))
    }

    pub async fn set_current_profile(&self, name: &ProfileName) -> Result<(), AppError> {
        self.request(self.inner.profiles().set_current(name.as_str()))
            .await
            .map_err(|error| from_gate("SetCurrentProfile", error))
    }

    pub async fn get_scene_collections(&self) -> Result<CollectionList, AppError> {
        self.request(self.inner.scene_collections().list())
            .await
            .map(|reply| CollectionList::reported(reply.collections, reply.current))
            .map_err(|error| from_gate("GetSceneCollectionList", error))
    }

    pub async fn set_current_scene_collection(
        &self,
        name: &CollectionName,
    ) -> Result<(), AppError> {
        self.request(self.inner.scene_collections().set_current(name.as_str()))
            .await
            .map_err(|error| from_gate("SetCurrentSceneCollection", error))
    }
}
