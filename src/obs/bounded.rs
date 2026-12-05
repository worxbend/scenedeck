//! Run independent OBS requests together without dropping their order.

use std::future::Future;

use futures_util::{stream, StreamExt};

pub(super) const MAX_CONCURRENT_OBS_REQUESTS: usize = super::requests::MAX_CONCURRENT_REQUESTS;

/// Run independent OBS requests concurrently while retaining input ordering.
///
/// Ordered buffering makes multiple failures deterministic: the earliest
/// input's error wins after already admitted requests have been drained.
pub(super) async fn collect_bounded_ordered<I, F, Fut, T, E>(
    inputs: I,
    concurrency: usize,
    request: F,
) -> Result<Vec<T>, E>
where
    I: IntoIterator,
    F: FnMut(I::Item) -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    // Drain admitted requests even after an error: dropping siblings would
    // abandon obws registrations and unnecessarily retire the connection.
    stream::iter(inputs)
        .map(request)
        .buffered(concurrency.max(1))
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect()
}
