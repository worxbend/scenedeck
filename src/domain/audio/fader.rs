//! Debouncing of fader drags into OBS volume commands.

use std::{collections::VecDeque, time::Duration};

use crate::domain::audio::gain::LinearGain;

pub(crate) const VOLUME_SLIDER_DEBOUNCE: Duration = Duration::from_millis(120);

/// Smallest loudness change worth a round trip to OBS.
///
/// Loudness is logarithmic, so the threshold is in decibels, not linear
/// multiplier: a fixed linear delta is a hairline near unity but many
/// decibels near silence, where it would swallow audible changes whole.
/// A drag that ends inside the threshold is never sent, leaving the fader
/// and OBS disagreeing by less than 0.1 dB — below anything audible.
const VOLUME_MEANINGFUL_DELTA_DB: f64 = 0.1;

// OBS gain events carry no command ID. Retain a bounded history of actual
// sends, oldest first, including the newest acknowledged value (snapshots can
// repeat an echo). One input's volume writes reach OBS in send order (the
// workspace runs one queue per input setting) and OBS echoes them in that
// order, so an echo of an older send retires it and every earlier one. An unmatched observation
// clears the history and remains authoritative.
const MAX_SENT_GAIN_HISTORY: usize = 32;

#[derive(Debug, Clone)]
pub(crate) struct VolumeChangeDebouncer {
    last_sent: Option<f64>,
    pending: Option<f64>,
    sent_history: VecDeque<f64>,
}

impl VolumeChangeDebouncer {
    pub(crate) fn new(initial_volume: f64) -> Self {
        Self {
            last_sent: Some(clamped_to_fader(initial_volume)),
            pending: None,
            sent_history: VecDeque::new(),
        }
    }

    pub(crate) fn queue(&mut self, volume_mul: f64) {
        self.pending = Some(clamped_to_fader(volume_mul));
    }

    pub(crate) fn take_due(&mut self) -> Option<f64> {
        let pending = self.pending.take()?;
        if self.should_send(pending) {
            self.mark_sent(pending);
            Some(pending)
        } else {
            None
        }
    }

    pub(crate) fn mark_sent(&mut self, volume_mul: f64) {
        let volume_mul = clamped_to_fader(volume_mul);
        self.last_sent = Some(volume_mul);
        if self.sent_history.len() == MAX_SENT_GAIN_HISTORY {
            self.sent_history.pop_front();
        }
        self.sent_history.push_back(volume_mul);
        self.pending = None;
    }

    /// Return whether the observation should replace the visible local value.
    /// An echo of a send older than the newest one is stale and leaves the
    /// fader at the newer send. An echo of the newest send cannot supersede a
    /// newer unsent edit. Other observations remain authoritative, including
    /// readback after a failed send.
    pub(crate) fn reset_to_observed(&mut self, volume_mul: f64) -> bool {
        let observed = LinearGain::new(volume_mul).clamped_to_fader();
        let echoed = self
            .sent_history
            .iter()
            .position(|&sent| LinearGain::new(sent).matches_at_obs_precision(observed));
        match echoed {
            Some(index) if index + 1 < self.sent_history.len() => {
                self.sent_history.drain(..=index);
                return false;
            }
            Some(_) if self.pending.is_some() => return false,
            Some(_) => {}
            None => self.sent_history.clear(),
        }
        self.last_sent = Some(observed.into());
        self.pending = None;
        true
    }

    fn should_send(&self, volume_mul: f64) -> bool {
        self.last_sent
            .map(|last| (decibels(volume_mul) - decibels(last)).abs() >= VOLUME_MEANINGFUL_DELTA_DB)
            .unwrap_or(true)
    }
}

fn clamped_to_fader(volume_mul: f64) -> f64 {
    LinearGain::new(volume_mul).clamped_to_fader().into()
}

fn decibels(volume_mul: f64) -> f64 {
    LinearGain::new(volume_mul).to_db().into()
}

#[cfg(test)]
mod tests;
