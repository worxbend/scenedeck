//! Bounded request admission and cancellation containment for obws 0.15.
//!
//! obws retains an unanswered registration when its request future is dropped.
//! Retire admission on cancellation/timeout instead of reusing that socket and
//! accumulating abandoned registrations. Retirement never retries a mutation.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};

use crate::infra::perf::{self, Counter};

pub(super) const MAX_CONCURRENT_REQUESTS: usize = 8;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) use crate::infra::error::ObsRetirement as RetirementReason;

/// Why the gate refused or abandoned a request.
///
/// Kept apart from obws transport errors: a fenced command or a missed
/// deadline must not read as "not connected" or as a connect timeout.
#[derive(Debug, thiserror::Error)]
pub(super) enum GateError {
    /// The caller's validity check failed before the first poll, so nothing
    /// reached the wire.
    #[error("request skipped because it no longer matches the current OBS state; it was not sent")]
    Stale,
    /// OBS did not answer before the request deadline. Admission is retired.
    #[error("OBS did not answer before the request deadline; the outcome is unknown and the request was not retried")]
    Timeout,
    /// This connection's admission is closed or retired.
    #[error("this OBS connection was retired; the request was abandoned and not retried")]
    Retired,
    /// OBS or the socket reported the failure.
    #[error(transparent)]
    Upstream(obws::error::Error),
}

pub(super) struct RequestGate {
    slots: Arc<Semaphore>,
    capacity: usize,
    drained: watch::Sender<u64>,
    shutdown_claimed: std::sync::atomic::AtomicBool,
    timeout: Option<Duration>,
    /// `None` while admission is open. The reason is this value, so a reader
    /// cannot observe a reason for a connection that is still open.
    retired: watch::Sender<Option<RetirementReason>>,
}

impl Default for RequestGate {
    fn default() -> Self {
        Self::new(MAX_CONCURRENT_REQUESTS, Some(REQUEST_TIMEOUT))
    }
}

impl RequestGate {
    pub(super) fn optional_image() -> Self {
        // Keep one unanswered optional registration until its reply or final
        // socket teardown. A UI deadline must not retire responsive controls.
        Self::new(1, None)
    }

    pub(super) fn shutdown() -> Self {
        Self::new(1, Some(REQUEST_TIMEOUT))
    }

    pub(super) fn close(&self) {
        self.slots.close();
    }

    pub(super) async fn drain_for_shutdown(&self) -> Result<(), GateError> {
        use std::sync::atomic::Ordering;
        if !self.slots.is_closed() || self.shutdown_claimed.swap(true, Ordering::AcqRel) {
            return Err(GateError::Retired);
        }
        let mut changed = self.drained.subscribe();
        let mut retirement = self.retired.subscribe();
        loop {
            changed.borrow_and_update();
            if retirement.borrow().is_some() {
                return Err(GateError::Retired);
            }
            if self.slots.available_permits() == self.capacity {
                return Ok(());
            }
            tokio::select! {
                _ = retirement.changed() => return Err(GateError::Retired),
                _ = changed.changed() => {}
            }
        }
    }

    fn new(capacity: usize, timeout: Option<Duration>) -> Self {
        let (retired, _) = watch::channel(None);
        Self {
            slots: Arc::new(Semaphore::new(capacity)),
            capacity,
            drained: watch::channel(0).0,
            shutdown_claimed: std::sync::atomic::AtomicBool::new(false),
            timeout,
            retired,
        }
    }

    pub(super) fn retire(&self) {
        self.retire_with_reason(RetirementReason::Cancelled);
    }

    pub(super) fn retire_with_reason(&self, reason: RetirementReason) {
        // A missed deadline outranks a cancellation: the outcome is unknown.
        self.retired.send_if_modified(|current| {
            let replaces = match *current {
                None => true,
                Some(RetirementReason::Cancelled) => reason == RetirementReason::Deadline,
                Some(RetirementReason::Deadline) => false,
            };
            if replaces {
                *current = Some(reason);
            }
            replaces
        });
    }

    pub(super) fn retirement_reason(&self) -> Option<RetirementReason> {
        *self.retired.borrow()
    }

    pub(super) async fn wait_retired(&self) {
        let mut retirement = self.retired.subscribe();
        while retirement.borrow_and_update().is_none() {
            if retirement.changed().await.is_err() {
                return;
            }
        }
    }

    pub(super) async fn run<T>(
        &self,
        request: impl Future<Output = obws::error::Result<T>>,
    ) -> Result<T, GateError> {
        self.run_if_valid(request, &|| true).await
    }

    pub(super) async fn run_if_valid<T>(
        &self,
        request: impl Future<Output = obws::error::Result<T>>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<T, GateError> {
        let mut retirement = self.retired.subscribe();
        if retirement.borrow().is_some() {
            return Err(GateError::Retired);
        }
        let permit = tokio::select! {
            biased;
            _ = retirement.changed() => return Err(GateError::Retired),
            permit = Arc::clone(&self.slots).acquire_owned() => match permit {
                Ok(permit) => permit,
                Err(_) => {
                    // Park refresh pipelines until final retirement instead of
                    // making admission closure look like a transport failure.
                    self.wait_retired().await;
                    return Err(GateError::Retired);
                }
            },
        };
        let mut lease = RequestLease {
            gate: self,
            permit: Some(permit),
            completed: false,
        };
        let response = tokio::select! {
            biased;
            _ = retirement.changed() => return Err(GateError::Retired),
            response = async {
                // Check only in the selected request branch, immediately before
                // the first upstream poll can register/transmit a mutation.
                if self.slots.is_closed() { return Ok(Admission::Closed); }
                if !valid() { return Ok(Admission::Stale); }
                perf::count(Counter::ObsRequest);
                match self.timeout {
                    Some(timeout) => tokio::time::timeout(timeout, request).await.map(Admission::Answered),
                    None => Ok(Admission::Answered(request.await)),
                }
            } => response,
        };
        let Ok(admission) = response else {
            self.retire_with_reason(RetirementReason::Deadline);
            return Err(GateError::Timeout);
        };
        // Skipping an unpolled request creates no abandoned registration.
        lease.completed = true;
        drop(lease);
        match admission {
            Admission::Answered(response) => response.map_err(GateError::Upstream),
            Admission::Stale => Err(GateError::Stale),
            Admission::Closed => {
                self.wait_retired().await;
                Err(GateError::Retired)
            }
        }
    }
}

/// How an admitted request left its selected branch before any deadline.
enum Admission<T> {
    Answered(obws::error::Result<T>),
    Stale,
    Closed,
}

struct RequestLease<'a> {
    gate: &'a RequestGate,
    permit: Option<OwnedSemaphorePermit>,
    completed: bool,
}

impl Drop for RequestLease<'_> {
    fn drop(&mut self) {
        if !self.completed {
            self.gate.retire();
        }
        self.permit.take();
        self.gate.drained.send_modify(|revision| *revision += 1);
    }
}

#[cfg(test)]
mod tests;
