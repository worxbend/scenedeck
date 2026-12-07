//! Bounded property reads for saved actions and independent input inspection.

use super::bounded::{collect_bounded_ordered, MAX_CONCURRENT_OBS_REQUESTS};
use super::client::identity::{input_id, source_id};
use super::client::ObsClient;
use crate::domain::workspace::operator_input::{
    resolve_input, InputIdentity, InputObservation, InputRead,
};
use obws::requests::inputs::InputId;

impl ObsClient {
    pub(crate) async fn get_operator_inputs(
        &self,
        inventory: &[InputIdentity],
        reads: &[InputRead],
    ) -> Vec<InputObservation> {
        let mut merged = Vec::new();
        for read in reads {
            read.merge_into(&mut merged);
        }
        let selected: Vec<_> = merged
            .iter()
            .filter_map(|read| {
                resolve_input(inventory, &read.target).map(|input| (input.clone(), read.clone()))
            })
            .collect();
        let observations = collect_bounded_ordered(
            selected,
            MAX_CONCURRENT_OBS_REQUESTS,
            |(input, read): (InputIdentity, InputRead)| async move {
                let parsed = match input
                    .target
                    .uuid
                    .as_deref()
                    .map(|id| id.parse().map(InputId::Uuid))
                    .transpose()
                {
                    Ok(id) => id,
                    Err(error) => {
                        return Ok::<_, std::convert::Infallible>(InputObservation {
                            target: input.target,
                            media: read.media.then(|| Err(error.to_string())),
                            filters: read.filters.then(|| Err(error.to_string())),
                        })
                    }
                };
                let name = input.target.name.clone();
                let media = if read.media {
                    Some(
                        self.request(self.inner.media_inputs().status(input_id(parsed, &name)))
                            .await
                            .map(super::mapper::map_media_status)
                            .map_err(|error| error.to_string()),
                    )
                } else {
                    None
                };
                let filters = if read.filters {
                    Some(
                        self.request(self.inner.filters().list(source_id(parsed, &name)))
                            .await
                            .map(|filters| {
                                filters
                                    .into_iter()
                                    .map(super::mapper::map_source_filter)
                                    .collect()
                            })
                            .map_err(|error| error.to_string()),
                    )
                } else {
                    None
                };
                Ok::<_, std::convert::Infallible>(InputObservation {
                    target: input.target,
                    media,
                    filters,
                })
            },
        )
        .await;
        // Each target keeps its own read error. The collector's error is uninhabited.
        observations.unwrap_or_else(|never| match never {})
    }
}

#[cfg(test)]
mod tests;
