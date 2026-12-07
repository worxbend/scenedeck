//! One sequential operation; no coalescing, reconnect replay, or invented success.
use super::*;
use crate::{
    controller::lifecycle::OperationKind,
    domain::{
        audio::{
            gain::LinearGain,
            preset::{
                PlannedInput, PresetInput, PresetOutcome, PresetPhase, PresetPlan, PresetProperty,
            },
        },
        revision::Generation,
        workspace::operator_input::resolve_input,
    },
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::domain::workspace::operator_input::InputIdentity;
use crate::presentation::error::user_message;

impl WorkspaceController {
    pub(crate) fn cancel_preset(&mut self) {
        self.preset_cancellation.fetch_add(1, Ordering::AcqRel);
    }
    pub(crate) fn preset(&mut self, plan: PresetPlan) {
        let busy = self
            .preset_task
            .as_ref()
            .is_some_and(|task| !task.is_finished());
        let admitted = plan.holds(Instant::now()) && !busy;
        let client = crate::infra::sync::lock_or_recover(self.slot.as_ref()).clone();
        let Some(client) = client.filter(|_| admitted) else {
            self.publish_preset_rejection(plan.epoch(), plan.id());
            return;
        };
        let (epoch, run) = (plan.epoch(), plan.id());
        let tx = self.tx.scoped(&self.scope);
        let cancellation = self.preset_cancellation.clone();
        let ticket = cancellation.load(Ordering::Acquire);
        let scope = self.scope.clone();
        // Spawning is the only scope-activity check, so a scope that retires
        // after the client was read still answers the run.
        self.preset_task = self.scope.spawn_reserved(&self.runtime, async move {
            for (index, input) in plan.inputs().iter().enumerate() {
                let topology = scope.graph_revision();
                let valid = || {
                    cancellation.load(Ordering::Acquire) == ticket
                        && tx.accepts_current_scope()
                        && scope.graph_revision() == topology
                        && client.retirement_reason().is_none()
                };
                let mut outcome = PresetOutcome::default();
                if !valid() {
                    outcome.phase = PresetPhase::Cancelled;
                } else if input.before.is_none() {
                    outcome.phase = PresetPhase::Missing;
                } else if !plan.holds(Instant::now()) {
                    outcome.phase = PresetPhase::Changed;
                } else {
                    outcome.phase = PresetPhase::Running;
                    if publish(&tx, &plan, index, &outcome).await.is_err() {
                        return;
                    }
                    let result =
                        apply_input(&client, &tx, &plan, index, input, &valid, &mut outcome).await;
                    if let Err(error) = result {
                        outcome.phase = if client.retirement_reason().is_some()
                            || outcome.gain_ack
                            || outcome.mute_ack
                        {
                            PresetPhase::Unconfirmed
                        } else if !valid() {
                            PresetPhase::Cancelled
                        } else {
                            PresetPhase::Failed
                        };
                        outcome.detail = Some(error);
                    }
                }
                if publish(&tx, &plan, index, &outcome).await.is_err() {
                    return;
                }
            }
        });
        if self.preset_task.is_none() {
            self.publish_preset_rejection(epoch, run);
        }
    }

    /// No protocol work was admitted. GTK fences the result by run and epoch.
    fn publish_preset_rejection(&self, epoch: Generation, run: Generation) {
        self.tx
            .publish_refusal(&self.runtime, AppEvent::PresetRejected { epoch, run });
    }
}

async fn publish(
    tx: &crate::controller::event_sender::EventSender,
    plan: &PresetPlan,
    index: usize,
    outcome: &PresetOutcome,
) -> Result<(), ()> {
    tx.send(AppEvent::PresetProgress {
        epoch: plan.epoch(),
        run: plan.id(),
        index,
        outcome: outcome.clone(),
    })
    .await
}

async fn read_shown(
    client: &ObsClient,
    identity: &InputIdentity,
) -> Result<Option<PresetInput>, String> {
    client
        .read_preset_input(identity)
        .await
        .map_err(|error| user_message(&error))
}

async fn apply_shown(
    client: &ObsClient,
    input: &PresetInput,
    property: PresetProperty,
    valid: &(impl Fn() -> bool + Sync),
) -> Result<(), String> {
    client
        .apply_preset_property(input, property, valid)
        .await
        .map_err(|error| user_message(&error))
}

fn to_gain(gain: impl Into<f64>) -> LinearGain {
    LinearGain::new(gain.into())
}

async fn apply_input(
    client: &ObsClient,
    tx: &crate::controller::event_sender::EventSender,
    plan: &PresetPlan,
    index: usize,
    input: &PlannedInput,
    valid: &(impl Fn() -> bool + Sync),
    outcome: &mut PresetOutcome,
) -> Result<(), String> {
    bounded_workspace_read(client, validate_scope(client, plan.scope())).await?;
    if !valid() {
        outcome.phase = PresetPhase::Cancelled;
        return Ok(());
    }
    let inventory = bounded_workspace_read(client, async {
        client
            .get_input_catalog()
            .await
            .map_err(|error| user_message(&error))
    })
    .await?;
    let Some(identity) = resolve_input(&inventory, &input.desired.target) else {
        outcome.phase = PresetPhase::Missing;
        return Ok(());
    };
    let Some(mut observed) = bounded_workspace_read(client, read_shown(client, identity)).await?
    else {
        outcome.phase = PresetPhase::Missing;
        return Ok(());
    };
    outcome.observed = Some(observed.clone());
    bounded_workspace_read(client, validate_scope(client, plan.scope())).await?;
    if !plan.holds(Instant::now()) {
        outcome.phase = PresetPhase::Changed;
        return Ok(());
    }
    if !valid() {
        outcome.phase = PresetPhase::Cancelled;
        return Ok(());
    }
    if input
        .before
        .as_ref()
        .is_none_or(|before| !before.same_values(&observed))
    {
        outcome.phase = PresetPhase::Changed;
        return Ok(());
    }
    if input.desired.same_values(&observed) {
        outcome.phase = PresetPhase::Unchanged;
        return Ok(());
    }
    let properties = if input.desired.muted {
        [PresetProperty::Mute, PresetProperty::Gain]
    } else {
        [PresetProperty::Gain, PresetProperty::Mute]
    };
    for property in properties {
        let changed = match property {
            PresetProperty::Gain => {
                !to_gain(observed.gain).matches_at_obs_precision(to_gain(input.desired.gain))
            }
            PresetProperty::Mute => observed.muted != input.desired.muted,
        };
        if !changed {
            continue;
        }
        bounded_workspace_read(client, validate_scope(client, plan.scope())).await?;
        if !valid() {
            outcome.phase = PresetPhase::Cancelled;
            return Ok(());
        }
        let evidence = tx
            .operation(
                OperationKind::AudioPreset {
                    epoch: plan.epoch(),
                    run: plan.id(),
                    index,
                    property,
                    input: identity.target.clone(),
                },
                client.endpoint().into(),
            )
            .map_err(|_refused| fl!(LANGUAGE_LOADER, "controller-workspace-admission-full"))?;
        let dispatched = AtomicBool::new(false);
        let desired = PresetInput {
            target: identity.target.clone(),
            ..input.desired.clone()
        };
        let result = bounded_workspace_read(
            client,
            apply_shown(client, &desired, property, &|| {
                if !valid() || !plan.is_fresh(Instant::now()) {
                    return false;
                }
                let landed = evidence.dispatch();
                dispatched.store(landed, Ordering::Release);
                landed
            }),
        )
        .await;
        if result.is_ok() {
            evidence.acknowledge();
            match property {
                PresetProperty::Gain => outcome.gain_ack = true,
                PresetProperty::Mute => outcome.mute_ack = true,
            }
        }
        if result.is_err()
            && dispatched.load(Ordering::Acquire)
            && client.retirement_reason().is_some()
        {
            evidence.unknown(result.clone().unwrap_err());
        } else {
            evidence.finish(result.clone());
        }
        result?;
        publish(tx, plan, index, outcome)
            .await
            .map_err(|()| fl!(LANGUAGE_LOADER, "controller-workspace-action-cancelled"))?;
        let mut expected = observed.clone();
        match property {
            PresetProperty::Gain => expected.gain = desired.gain,
            PresetProperty::Mute => expected.muted = desired.muted,
        }
        let Some(readback) = bounded_workspace_read(client, read_shown(client, identity)).await?
        else {
            outcome.phase = PresetPhase::Unconfirmed;
            return Ok(());
        };
        outcome.observed = Some(readback.clone());
        bounded_workspace_read(client, validate_scope(client, plan.scope())).await?;
        if !valid() {
            outcome.phase = PresetPhase::Unconfirmed;
            return Ok(());
        }
        if !expected.same_values(&readback) {
            outcome.phase = PresetPhase::Changed;
            return Ok(());
        }
        observed = readback;
    }
    outcome.phase = if input.desired.same_values(&observed) {
        PresetPhase::Observed
    } else {
        PresetPhase::Unconfirmed
    };
    Ok(())
}

#[cfg(test)]
mod tests;
