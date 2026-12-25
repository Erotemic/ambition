//! Deterministic in-memory load coordination and barrier derivation.

use std::collections::BTreeMap;

use bevy::prelude::Resource;

use crate::{
    BarrierReadiness, DiscoveryForecast, EstimateBasis, LoadBarrierId, LoadBarrierSnapshot,
    LoadBarrierSpec, LoadCommand, LoadCommitRejection, LoadEvent, LoadId, LoadPlanSpec,
    LoadPlanState, LoadWorkId, LoadWorkSpec, LoadWorkState, ProgressEstimate,
};

#[derive(Clone, Debug)]
struct WorkRecord {
    spec: LoadWorkSpec,
    state: LoadWorkState,
}

#[derive(Clone, Debug)]
struct BarrierRecord {
    spec: LoadBarrierSpec,
    commit_authorized: bool,
}

#[derive(Clone, Debug)]
struct PlanRecord {
    spec: LoadPlanSpec,
    state: LoadPlanState,
    barriers: BTreeMap<LoadBarrierId, BarrierRecord>,
    work: BTreeMap<LoadWorkId, WorkRecord>,
}

#[derive(Resource, Default)]
pub struct LoadCoordinator {
    plans: BTreeMap<LoadId, PlanRecord>,
}

impl LoadCoordinator {
    pub fn contains(&self, load: &LoadId) -> bool {
        self.plans.contains_key(load)
    }

    pub fn plan_state(&self, load: &LoadId) -> Option<LoadPlanState> {
        self.plans.get(load).map(|plan| plan.state)
    }

    /// Mutate an ACTIVE plan and report the change, in one operation.
    ///
    /// ⭐ THE EMISSION IS NOT THE CALLER'S TO REMEMBER. Seven `apply` arms each
    /// spelled the same three steps — find the active plan, mutate it, push
    /// `PlanChanged` — so "a successful plan mutation is observable" was a fact
    /// stated seven times and true only by everyone's diligence. It is stated
    /// here now, and an arm that mutates through this helper cannot fail to
    /// announce it.
    ///
    /// `change` returns whether it actually changed anything: a `RemoveWork` for
    /// an id that is not there found its plan and did nothing, and a listener
    /// that re-derives a snapshot on every `PlanChanged` should not be woken for
    /// it.
    ///
    /// ⚠ NOT used by `Begin`, deliberately. That arm creates the plan rather
    /// than mutating an existing one, so there is no active plan to find, and
    /// folding it in would mean a helper whose first job is to decide which of
    /// two things it is doing.
    fn mutate_plan(
        &mut self,
        load_id: LoadId,
        events: &mut Vec<LoadEvent>,
        change: impl FnOnce(&mut PlanRecord) -> bool,
    ) {
        let Some(plan) = self.active_plan_mut(&load_id) else {
            return;
        };
        if change(plan) {
            events.push(LoadEvent::PlanChanged { load_id });
        }
    }

    pub fn apply(&mut self, command: LoadCommand) -> Vec<LoadEvent> {
        let mut events = Vec::new();
        match command {
            LoadCommand::Begin(spec) => {
                if let Some(old) = spec.supersedes.clone() {
                    if let Some(plan) = self.plans.get_mut(&old) {
                        plan.state = LoadPlanState::Superseded;
                        events.push(LoadEvent::PlanSuperseded {
                            load_id: old,
                            replacement: spec.id.clone(),
                        });
                    }
                }
                let id = spec.id.clone();
                self.plans.insert(
                    id.clone(),
                    PlanRecord {
                        spec,
                        state: LoadPlanState::Active,
                        barriers: BTreeMap::new(),
                        work: BTreeMap::new(),
                    },
                );
                events.push(LoadEvent::PlanChanged { load_id: id });
            }
            LoadCommand::DeclareBarrier { load_id, spec } => {
                self.mutate_plan(load_id, &mut events, |plan| {
                    plan.barriers.insert(
                        spec.id.clone(),
                        BarrierRecord {
                            spec,
                            commit_authorized: false,
                        },
                    );
                    true
                });
            }
            LoadCommand::SetDiscovery {
                load_id,
                barrier_id,
                open,
                forecast,
            } => {
                self.mutate_plan(load_id, &mut events, |plan| {
                    let Some(barrier) = plan.barriers.get_mut(&barrier_id) else {
                        return false;
                    };
                    barrier.spec.discovery_open = open;
                    barrier.spec.forecast = forecast;
                    true
                });
            }
            LoadCommand::UpsertWork { load_id, spec } => {
                self.mutate_plan(load_id, &mut events, |plan| {
                    let state = plan
                        .work
                        .get(&spec.id)
                        .map(|record| record.state.clone())
                        .unwrap_or(LoadWorkState::Planned);
                    plan.work
                        .insert(spec.id.clone(), WorkRecord { spec, state });
                    true
                });
            }
            LoadCommand::SetWorkState {
                load_id,
                work_id,
                state,
            } => {
                self.mutate_plan(load_id, &mut events, |plan| {
                    let Some(work) = plan.work.get_mut(&work_id) else {
                        return false;
                    };
                    work.state = state;
                    true
                });
            }
            LoadCommand::RemoveWork { load_id, work_id } => {
                self.mutate_plan(load_id, &mut events, |plan| {
                    plan.work.remove(&work_id).is_some()
                });
            }
            LoadCommand::SetWorkPriority {
                load_id,
                work_id,
                priority,
            } => {
                self.mutate_plan(load_id, &mut events, |plan| {
                    let Some(work) = plan.work.get_mut(&work_id) else {
                        return false;
                    };
                    work.spec.priority = priority;
                    true
                });
            }
            LoadCommand::PromoteWork {
                load_id,
                work_id,
                barrier_id,
            } => {
                self.mutate_plan(load_id, &mut events, |plan| {
                    let Some(work) = plan.work.get_mut(&work_id) else {
                        return false;
                    };
                    work.spec.requirement.add_barrier(barrier_id);
                    true
                });
            }
            LoadCommand::Cancel { load_id } => {
                if let Some(plan) = self.plans.get_mut(&load_id) {
                    plan.state = LoadPlanState::Cancelled;
                    events.push(LoadEvent::PlanCancelled { load_id });
                }
            }
            LoadCommand::RequestCommit {
                load_id,
                barrier_id,
            } => match self.request_commit(&load_id, &barrier_id) {
                Ok(()) => events.push(LoadEvent::CommitAuthorized {
                    load_id,
                    barrier_id,
                }),
                Err(reason) => events.push(LoadEvent::CommitRejected {
                    load_id,
                    barrier_id,
                    reason,
                }),
            },
        }
        events
    }

    /// Authorize the single atomic activation associated with a ready barrier.
    ///
    /// Shells and headless hosts call this at the final handoff point. Merely
    /// observing `Ready` is not authorization: cancellation, supersession, and
    /// duplicate activation are rejected here.
    pub fn request_commit(
        &mut self,
        load_id: &LoadId,
        barrier_id: &LoadBarrierId,
    ) -> Result<(), LoadCommitRejection> {
        let snapshot = self
            .snapshot(load_id, barrier_id)
            .ok_or(LoadCommitRejection::UnknownBarrier)?;
        if !snapshot.ready() {
            return Err(LoadCommitRejection::BarrierNotReady(snapshot.readiness));
        }
        let barrier = self
            .plans
            .get_mut(load_id)
            .and_then(|plan| plan.barriers.get_mut(barrier_id))
            .ok_or(LoadCommitRejection::UnknownBarrier)?;
        if barrier.commit_authorized {
            return Err(LoadCommitRejection::AlreadyAuthorized);
        }
        barrier.commit_authorized = true;
        Ok(())
    }

    /// Whether the barrier's single activation was already authorized. A
    /// contributor may reopen a settled answer only before this.
    pub fn commit_authorized(&self, load_id: &LoadId, barrier_id: &LoadBarrierId) -> bool {
        self.plans
            .get(load_id)
            .and_then(|plan| plan.barriers.get(barrier_id))
            .is_some_and(|barrier| barrier.commit_authorized)
    }

    pub fn snapshot(
        &self,
        load_id: &LoadId,
        barrier_id: &LoadBarrierId,
    ) -> Option<LoadBarrierSnapshot> {
        let plan = self.plans.get(load_id)?;
        let barrier = plan.barriers.get(barrier_id)?;
        let required: Vec<_> = plan
            .work
            .values()
            .filter(|record| record.spec.requirement.is_required_for(barrier_id))
            .collect();

        let completed_steps = required
            .iter()
            .filter(|work| work.state.is_complete())
            .count();
        let active_steps = required
            .iter()
            .filter(|work| matches!(&work.state, LoadWorkState::Running { .. }))
            .count();
        let known_remaining_steps = required
            .iter()
            .filter(|work| {
                !work.state.is_complete()
                    && !matches!(
                        &work.state,
                        LoadWorkState::Failed(_) | LoadWorkState::Cancelled
                    )
            })
            .count();
        let failures: Vec<_> = required
            .iter()
            .filter_map(|work| match &work.state {
                LoadWorkState::Failed(failure) => Some(failure.clone()),
                _ => None,
            })
            .collect();
        let failed_steps = failures.len();
        let cancelled_steps = required
            .iter()
            .filter(|work| matches!(&work.state, LoadWorkState::Cancelled))
            .count();

        let readiness = match plan.state {
            LoadPlanState::Cancelled => BarrierReadiness::Cancelled,
            LoadPlanState::Superseded => BarrierReadiness::Superseded,
            LoadPlanState::Active if failed_steps > 0 => BarrierReadiness::Failed,
            LoadPlanState::Active if cancelled_steps > 0 => BarrierReadiness::Cancelled,
            LoadPlanState::Active
                if !barrier.spec.discovery_open
                    && required.iter().all(|work| work.state.is_complete()) =>
            {
                BarrierReadiness::Ready
            }
            LoadPlanState::Active => BarrierReadiness::Preparing,
        };

        let estimated_additional_steps = barrier
            .spec
            .forecast
            .as_ref()
            .and_then(|forecast| forecast.additional_steps.clone());
        let estimated_total_remaining_steps = estimated_additional_steps.as_ref().map(|range| {
            range.start().saturating_add(known_remaining_steps)
                ..=range.end().saturating_add(known_remaining_steps)
        });

        Some(LoadBarrierSnapshot {
            load_id: load_id.clone(),
            barrier_id: barrier_id.clone(),
            label: barrier.spec.label.clone(),
            readiness,
            discovery_open: barrier.spec.discovery_open,
            completed_steps,
            active_steps,
            known_remaining_steps,
            failed_steps,
            cancelled_steps,
            estimated_additional_steps,
            estimated_total_remaining_steps,
            completed_labels: plan
                .work
                .values()
                .filter(|work| work.state.is_complete())
                .map(|work| work.spec.label.clone())
                .collect(),
            active_labels: plan
                .work
                .values()
                .filter(|work| matches!(&work.state, LoadWorkState::Running { .. }))
                .map(|work| work.spec.label.clone())
                .collect(),
            remaining_labels: required
                .iter()
                .filter(|work| matches!(&work.state, LoadWorkState::Planned))
                .map(|work| work.spec.label.clone())
                .collect(),
            streamable_labels: plan
                .work
                .values()
                .filter(|work| {
                    matches!(
                        work.spec.requirement,
                        crate::ActivationRequirement::Degradable
                    ) && !work.state.is_complete()
                })
                .map(|work| work.spec.label.clone())
                .collect(),
            speculative_labels: plan
                .work
                .values()
                .filter(|work| {
                    matches!(
                        work.spec.requirement,
                        crate::ActivationRequirement::Speculative
                    ) && !work.state.is_complete()
                })
                .map(|work| work.spec.label.clone())
                .collect(),
            failures,
            estimate: estimate_progress(
                &required,
                barrier.spec.discovery_open,
                barrier.spec.forecast.as_ref(),
            ),
        })
    }

    pub fn plan_label(&self, load_id: &LoadId) -> Option<&str> {
        self.plans.get(load_id).map(|plan| plan.spec.label.as_str())
    }

    /// Remove a completed, cancelled, superseded, or retired route plan from
    /// resident authority. Historical telemetry belongs elsewhere.
    pub fn retire(&mut self, load_id: &LoadId) -> bool {
        self.plans.remove(load_id).is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }

    /// No barrier of an active plan is still preparing: every load something
    /// waits on has finished, failed or been cancelled. A plan stays held while
    /// its route runs, so an active plan is not by itself work in flight, and
    /// work no barrier requires (a prefetch) is not waited on.
    pub fn barriers_settled(&self) -> bool {
        self.plans.iter().all(|(load_id, plan)| {
            plan.state != LoadPlanState::Active
                || plan.barriers.keys().all(|barrier_id| {
                    self.snapshot(load_id, barrier_id)
                        .is_none_or(|snapshot| snapshot.readiness != BarrierReadiness::Preparing)
                })
        })
    }

    /// Why each failed work of an active plan failed. A route that needs one
    /// stays pending.
    pub fn failures(&self) -> impl Iterator<Item = &crate::LoadFailure> {
        self.plans.values().filter(|plan| plan.state == LoadPlanState::Active).flat_map(|plan| {
            plan.work.values().filter_map(|work| match &work.state {
                LoadWorkState::Failed(failure) => Some(failure),
                _ => None,
            })
        })
    }

    pub fn len(&self) -> usize {
        self.plans.len()
    }

    fn active_plan_mut(&mut self, load_id: &LoadId) -> Option<&mut PlanRecord> {
        self.plans
            .get_mut(load_id)
            .filter(|plan| plan.state == LoadPlanState::Active)
    }
}

fn estimate_progress(
    required: &[&WorkRecord],
    discovery_open: bool,
    forecast: Option<&DiscoveryForecast>,
) -> Option<ProgressEstimate> {
    if required.is_empty() && !discovery_open {
        return Some(ProgressEstimate {
            fraction: 1.0,
            confidence: crate::EstimateConfidence::High,
            basis: EstimateBasis::EqualSteps,
            provenance: "empty closed barrier".to_owned(),
            may_decrease: false,
        });
    }
    if discovery_open && forecast.and_then(|item| item.additional_weight).is_none() {
        return None;
    }

    let weighted = required
        .iter()
        .filter(|work| work.spec.estimated_weight.is_some())
        .count();
    let basis = if weighted == 0 {
        EstimateBasis::EqualSteps
    } else if weighted == required.len() {
        EstimateBasis::AuthoredWeights
    } else {
        EstimateBasis::MixedWeights
    };
    let mut total_weight = 0.0;
    let mut completed_weight = 0.0;
    for work in required {
        let weight = work
            .spec
            .estimated_weight
            .filter(|weight| weight.is_finite() && *weight > 0.0)
            .unwrap_or(1.0);
        total_weight += weight;
        completed_weight += weight * work.state.fraction();
    }
    if let Some(additional) = forecast.and_then(|item| item.additional_weight) {
        if !additional.is_finite() || additional < 0.0 {
            return None;
        }
        total_weight += additional;
    }
    if total_weight <= f32::EPSILON {
        return None;
    }
    Some(ProgressEstimate {
        fraction: (completed_weight / total_weight).clamp(0.0, 1.0),
        confidence: forecast
            .map(|item| item.confidence)
            .unwrap_or(crate::EstimateConfidence::High),
        basis,
        provenance: forecast
            .map(|item| item.provenance.clone())
            .unwrap_or_else(|| "known required work".to_owned()),
        may_decrease: discovery_open,
    })
}
