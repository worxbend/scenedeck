//! Bounded request admission and cancellation containment for obws 0.15.
//!
//! obws retains an unanswered registration when its request future is dropped.
//! Retire admission on cancellation/timeout instead of reusing that socket and
//! accumulating abandoned registrations. Retirement never retries a mutation.
//! Writes take one extra turn: a later write waits until the earlier one has
//! a reply, so it cannot pass that write on the socket. Reads do not.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};

use crate::infra::perf::{self, Counter};

pub(super) const MAX_CONCURRENT_REQUESTS: usize = 8;
/// Writes share one turn. A later write waits for the earlier reply.
const MAX_CONCURRENT_WRITES: usize = 1;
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
    /// OBS sent a monitor type this build does not know. It is not Off.
    #[error("OBS reported an audio monitor type this version does not recognize")]
    UnknownMonitor,
}

pub(super) struct RequestGate {
    slots: Arc<Semaphore>,
    /// One in-flight write. Held until that write has a reply.
    writes: Arc<Semaphore>,
    capacity: usize,
    drained: watch::Sender<u64>,
    shutdown_claimed: std::sync::atomic::AtomicBool,
    timeout: Option<Duration>,
    /// `None` while admission is open. The reason is this value, so a reader
    /// cannot observe a reason for a connection that is still open.
    retired: watch::Sender<Option<RetirementReason>>,
    /// Writes parked on [`Self::writes`]. Tests use this to prove a later
    /// write has not touched the socket. Production never reads it.
    #[cfg(test)]
    write_waiters: std::sync::atomic::AtomicUsize,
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
            if let Some(reason) = *retirement.borrow() {
                return Err(shutdown_retirement(reason));
            }
            if self.slots.available_permits() == self.capacity {
                return Ok(());
            }
            tokio::select! {
                _ = retirement.changed() => {
                    return Err(shutdown_retirement_after(&retirement));
                }
                _ = changed.changed() => {}
            }
        }
    }

    fn new(capacity: usize, timeout: Option<Duration>) -> Self {
        let (retired, _) = watch::channel(None);
        Self {
            slots: Arc::new(Semaphore::new(capacity)),
            writes: Arc::new(Semaphore::new(MAX_CONCURRENT_WRITES)),
            capacity,
            drained: watch::channel(0).0,
            shutdown_claimed: std::sync::atomic::AtomicBool::new(false),
            timeout,
            retired,
            #[cfg(test)]
            write_waiters: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    #[cfg(test)]
    pub(super) fn waiting_writes(&self) -> usize {
        self.write_waiters
            .load(std::sync::atomic::Ordering::Acquire)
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

    /// Run `request` only after every earlier write has a reply.
    ///
    /// The turn is held until this call returns, including when `valid`
    /// skips the send. A dropped wait releases the turn and does not poll
    /// `request`.
    pub(super) async fn run_mutation<T>(
        &self,
        request: impl Future<Output = obws::error::Result<T>>,
        valid: &(impl Fn() -> bool + Sync),
    ) -> Result<T, GateError> {
        let _turn = self.acquire_write_turn().await?;
        self.run_if_valid(request, valid).await
    }

    async fn acquire_write_turn(&self) -> Result<OwnedSemaphorePermit, GateError> {
        let mut retirement = self.retired.subscribe();
        if retirement.borrow().is_some() {
            return Err(GateError::Retired);
        }
        #[cfg(test)]
        let _waiting = {
            // Count the waiter before parking so a test can see the turn is
            // taken. Dropping the wait, including cancellation, clears it.
            WriteWaiter::enter(&self.write_waiters)
        };
        let permit = tokio::select! {
            biased;
            _ = retirement.changed() => return Err(GateError::Retired),
            permit = Arc::clone(&self.writes).acquire_owned() => permit,
        };
        #[cfg(test)]
        drop(_waiting);
        // This gate never closes the write lane. A closed semaphore means
        // the lane can no longer admit a write.
        permit.map_err(|_| GateError::Retired)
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
            _ = retirement.changed() => return Err(shutdown_retirement_after(&retirement)),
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

/// A write parked in [`RequestGate::acquire_write_turn`].
#[cfg(test)]
struct WriteWaiter<'a> {
    left: &'a std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl<'a> WriteWaiter<'a> {
    fn enter(left: &'a std::sync::atomic::AtomicUsize) -> Self {
        left.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        Self { left }
    }
}

#[cfg(test)]
impl Drop for WriteWaiter<'_> {
    fn drop(&mut self) {
        self.left.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

fn shutdown_retirement(reason: RetirementReason) -> GateError {
    match reason {
        RetirementReason::Deadline => GateError::Timeout,
        RetirementReason::Cancelled => GateError::Retired,
    }
}

/// A closed watch has no reason left. That is still a retire, not a deadline.
fn shutdown_retirement_after(retirement: &watch::Receiver<Option<RetirementReason>>) -> GateError {
    match *retirement.borrow() {
        Some(reason) => shutdown_retirement(reason),
        None => GateError::Retired,
    }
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
