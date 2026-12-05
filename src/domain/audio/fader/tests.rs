use super::*;
use crate::domain::audio::gain::{LinearGain, VolumeDb};

fn gain_at(db: f64) -> LinearGain {
    VolumeDb::clamped(db).to_gain()
}

fn gain(mul: f64) -> LinearGain {
    LinearGain::new(mul)
}

/// The gain OBS stores: the sent value rounded to f32 and back.
fn echoed(sent: LinearGain) -> LinearGain {
    LinearGain::new(f64::from(f64::from(sent) as f32))
}

#[test]
fn debouncer_coalesces_pending_slider_values() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(0.5));

    debouncer.queue(gain(0.54));
    debouncer.queue(gain(0.61));

    assert_eq!(debouncer.take_due(), Some(gain(0.61)));
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn debouncer_ignores_tiny_changes_after_debounce() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(0.5));

    debouncer.queue(gain(0.503));

    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn debouncer_measures_significance_in_decibels_not_multiplier() {
    // A 0.0049 linear step is nothing near unity but over 15 dB near
    // silence, where swallowing it would leave the fader and OBS
    // audibly disagreeing.
    let mut debouncer = VolumeChangeDebouncer::new(gain(0.001));

    debouncer.queue(gain(0.0059));

    assert_eq!(debouncer.take_due(), Some(gain(0.0059)));
}

#[test]
fn delayed_sent_echo_preserves_newer_pending_gain() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    let sent = gain_at(-6.0);
    let newer = gain_at(-9.0);
    debouncer.queue(sent);
    assert_eq!(debouncer.take_due(), Some(sent));
    debouncer.queue(newer);

    // OBS accepts single-precision gain, so its echo need not be bit-identical.
    debouncer.reset_to_observed(echoed(sent));

    assert_eq!(debouncer.take_due(), Some(newer));
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn multiple_outstanding_sends_preserve_newer_pending_gain() {
    for reverse_echoes in [false, true] {
        let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
        let a = gain_at(-6.0);
        let b = gain_at(-9.0);
        let c = gain_at(-12.0);
        debouncer.queue(a);
        assert_eq!(debouncer.take_due(), Some(a));
        debouncer.queue(b);
        assert_eq!(debouncer.take_due(), Some(b));
        debouncer.queue(c);

        let echoes = if reverse_echoes { [b, a] } else { [a, b] };
        for echo in echoes {
            assert!(
                !debouncer.reset_to_observed(echoed(echo)),
                "an outstanding own echo replaced the newer local edit"
            );
        }
        assert_eq!(debouncer.take_due(), Some(c));
        assert_eq!(debouncer.take_due(), None);
    }
}

#[test]
fn old_echo_does_not_rebase_a_newer_send() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.mark_sent(gain(0.5));
    debouncer.mark_sent(gain(0.3));
    debouncer.queue(gain(0.5));

    assert!(!debouncer.reset_to_observed(gain(0.5)));
    assert_eq!(debouncer.take_due(), Some(gain(0.5)));
}

#[test]
fn older_echo_after_a_newer_send_leaves_the_fader_at_the_newer_send() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    let a = gain_at(-6.0);
    let b = gain_at(-9.0);
    debouncer.mark_sent(a);
    debouncer.mark_sent(b);

    assert!(
        !debouncer.reset_to_observed(echoed(a)),
        "the echo of an older send moved the fader back"
    );
    assert!(debouncer.reset_to_observed(echoed(b)));
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn older_echo_retires_its_send_so_a_repeat_of_that_gain_is_authoritative() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    let a = gain_at(-6.0);
    let b = gain_at(-9.0);
    debouncer.mark_sent(a);
    debouncer.mark_sent(b);

    assert!(!debouncer.reset_to_observed(a));
    // Readback after the send of `b` failed: OBS still holds `a`.
    assert!(debouncer.reset_to_observed(a));
    debouncer.queue(b);
    assert_eq!(debouncer.take_due(), Some(b));
}

#[test]
fn echo_matching_uses_the_obs_single_precision_rule() {
    // Two gains a hair apart on either side of an f32 rounding midpoint:
    // OBS stores them as different single-precision gains.
    let midpoint = 0.5 + f64::from(f32::EPSILON) / 4.0;
    let sent = gain(midpoint - 1e-12);
    let observed = gain(midpoint + 1e-12);
    assert!(!sent.matches_at_obs_precision(observed));
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.mark_sent(sent);
    debouncer.queue(gain(0.3));

    assert!(
        debouncer.reset_to_observed(observed),
        "a gain OBS holds differently was taken for an own echo"
    );
}

#[test]
fn unmatched_external_gain_retires_all_sent_history() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.mark_sent(gain(0.5));
    debouncer.mark_sent(gain(0.3));
    debouncer.queue(gain(0.2));
    // Close to A, but well outside f32 round-trip precision.
    assert!(debouncer.reset_to_observed(gain(0.50001)));
    assert_eq!(debouncer.take_due(), None);
    debouncer.queue(gain(0.1));
    assert!(debouncer.reset_to_observed(gain(0.5)));
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn sent_gain_history_is_bounded_and_evicts_oldest_first() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    for index in 1..=MAX_SENT_GAIN_HISTORY + 1 {
        debouncer.mark_sent(gain(index as f64 / 100.0));
    }
    assert_eq!(debouncer.sent_history.len(), MAX_SENT_GAIN_HISTORY);
    debouncer.queue(gain(0.7));
    assert!(!debouncer.reset_to_observed(gain(0.02)));
    assert!(
        debouncer.reset_to_observed(gain(0.01)),
        "evicted sends are no longer own echoes"
    );
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn repeated_sent_echoes_preserve_the_same_pending_gain() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.mark_sent(gain(0.5));
    debouncer.queue(gain(0.3));

    assert!(!debouncer.reset_to_observed(gain(0.5)));
    assert!(!debouncer.reset_to_observed(gain(0.5)));
    assert_eq!(debouncer.take_due(), Some(gain(0.3)));
}

#[test]
fn external_gain_supersedes_pending_local_intent() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.mark_sent(gain(0.5));
    debouncer.queue(gain(0.3));

    assert!(debouncer.reset_to_observed(gain(0.7)));
    assert_eq!(debouncer.take_due(), None);
    debouncer.queue(gain(0.7));
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn failed_send_readback_reconciles_without_suppressing_retry() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.mark_sent(gain(0.5));
    debouncer.queue(gain(0.3));

    assert!(debouncer.reset_to_observed(gain(1.0)));
    assert_eq!(debouncer.take_due(), None);
    debouncer.queue(gain(0.5));
    assert_eq!(debouncer.take_due(), Some(gain(0.5)));
}

#[test]
fn initial_observation_is_not_mistaken_for_a_sent_echo() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.queue(gain(0.3));

    assert!(debouncer.reset_to_observed(gain(1.0)));
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn sent_echo_without_a_newer_edit_reconciles_normally() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(1.0));
    debouncer.mark_sent(gain(0.5));

    assert!(debouncer.reset_to_observed(gain(0.5)));
    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn debouncer_resets_to_observed_obs_volume() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(0.5));

    debouncer.queue(gain(0.8));
    debouncer.reset_to_observed(gain(0.8));
    debouncer.queue(gain(0.802));

    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn debouncer_immediate_send_clears_pending_slider_value() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(0.5));

    debouncer.queue(gain(0.8));
    debouncer.mark_sent(gain(0.6));

    assert_eq!(debouncer.take_due(), None);
}

#[test]
fn debouncer_sanitizes_queued_and_immediate_values() {
    let mut debouncer = VolumeChangeDebouncer::new(gain(0.5));

    debouncer.queue(gain(f64::NAN));
    assert_eq!(debouncer.take_due(), Some(gain(0.0)));

    debouncer.mark_sent(LinearGain::new(f64::from(gain_at(0.0)) + 1.0));
    debouncer.queue(gain(f64::INFINITY));
    assert_eq!(debouncer.take_due(), Some(gain(0.0)));
}
