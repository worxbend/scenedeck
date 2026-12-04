//! Debouncing of fader drags into OBS volume commands.

use std::{collections::VecDeque, time::Duration};

use crate::domain::audio::gain::LinearGain;

pub const VOLUME_SLIDER_DEBOUNCE: Duration = Duration::from_millis(120);

/// Smallest loudness change worth a round trip to OBS.
///
/// Loudness is logarithmic, so the threshold is in decibels, not linear
/// multiplier: a fixed linear delta is a hairline near unity but many
/// decibels near silence, where it would swallow audible changes whole.
/// A drag that ends inside the threshold is never sent, leaving the fader
/// and OBS disagreeing by less than 0.1 dB — below anything audible.
const VOLUME_MEANINGFUL_DELTA_DB: f64 = 0.1;

// OBS gain events carry no command ID. Retain a bounded history of actual
// sends, including acknowledged values (snapshots can repeat an echo). An
// unmatched observation clears the history and remains authoritative.
const MAX_SENT_GAIN_HISTORY: usize = 32;

#[derive(Debug, Clone)]
pub struct VolumeChangeDebouncer {
    last_sent: Option<f64>,
    pending: Option<f64>,
    sent_history: VecDeque<f64>,
}

impl VolumeChangeDebouncer {
    pub fn new(initial_volume: f64) -> Self {
        Self {
            last_sent: Some(clamped_to_fader(initial_volume)),
            pending: None,
            sent_history: VecDeque::new(),
        }
    }

    pub fn queue(&mut self, volume_mul: f64) {
        self.pending = Some(clamped_to_fader(volume_mul));
    }

    pub fn take_due(&mut self) -> Option<f64> {
        let pending = self.pending.take()?;
        if self.should_send(pending) {
            self.mark_sent(pending);
            Some(pending)
        } else {
            None
        }
    }

    pub fn mark_sent(&mut self, volume_mul: f64) {
        let volume_mul = clamped_to_fader(volume_mul);
        self.last_sent = Some(volume_mul);
        if self.sent_history.len() == MAX_SENT_GAIN_HISTORY {
            self.sent_history.pop_front();
        }
        self.sent_history.push_back(volume_mul);
        self.pending = None;
    }

    /// Return whether the observation should replace the visible local value.
    /// An echo of any retained send cannot supersede a newer unsent edit. Other
    /// observations remain authoritative, including readback after a failed send.
    pub fn reset_to_observed(&mut self, volume_mul: f64) -> bool {
        let volume_mul = clamped_to_fader(volume_mul);
        let sent_echo = self.sent_history.iter().any(|sent| {
            // OBS receives f32 gain; tolerate its round-trip representation only.
            (sent - volume_mul).abs() <= f64::from(f32::EPSILON) * sent.abs().max(volume_mul.abs())
        });
        if sent_echo && self.pending.is_some() {
            // Do not move the send baseline backwards to an older acknowledgement.
            return false;
        }
        self.last_sent = Some(volume_mul);
        if !sent_echo {
            self.sent_history.clear();
        }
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
