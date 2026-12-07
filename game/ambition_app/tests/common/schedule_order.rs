//! Schedule-graph questions a test asks of the shipped sim schedule.

use std::collections::{HashSet, VecDeque};

use bevy::ecs::schedule::graph::Direction;
use bevy::ecs::schedule::{NodeId, ScheduleGraph};

/// The nodes ordered after `start`: a dependency edge from a node, or from a
/// set that contains it, puts the target and everything inside the target
/// after it.
#[allow(dead_code)]
pub(crate) fn after(graph: &ScheduleGraph, start: NodeId) -> HashSet<NodeId> {
    let hierarchy = graph.hierarchy().graph();
    let dependency = graph.dependency().graph();
    let containers = |node: NodeId| {
        let mut found = Vec::new();
        let mut queue = vec![node];
        while let Some(next) = queue.pop() {
            for parent in hierarchy.neighbors_directed(next, Direction::Incoming) {
                found.push(parent);
                queue.push(parent);
            }
        }
        found
    };
    let members = |node: NodeId| {
        let mut found = vec![node];
        let mut queue = vec![node];
        while let Some(next) = queue.pop() {
            for child in hierarchy.neighbors_directed(next, Direction::Outgoing) {
                found.push(child);
                queue.push(child);
            }
        }
        found
    };
    let mut after = HashSet::new();
    let mut expanded = HashSet::new();
    let mut queue: VecDeque<NodeId> = std::iter::once(start).chain(containers(start)).collect();
    while let Some(node) = queue.pop_front() {
        if !expanded.insert(node) {
            continue;
        }
        for target in dependency.neighbors_directed(node, Direction::Outgoing) {
            for member in members(target) {
                if after.insert(member) {
                    queue.push_back(member);
                    queue.extend(containers(member));
                }
            }
        }
    }
    after
}
