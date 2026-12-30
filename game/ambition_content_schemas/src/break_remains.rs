//! The loose pieces that a prop leaves when it breaks.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ambition_content_pack::{
    CapabilityId, ContentKind, ContentSchemaHandler, DiagnosticCode, FacetOutcome, FacetSource,
    RuntimeDisposition, SchemaId, SchemaRegistration, SchemaVersion, UnresolvedContentRef,
};
use serde::Deserialize;

pub const SCHEMA: &str = "break_remains";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remains {
    pub remains: BTreeMap<String, Packing>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Packing {
    pub frame: (f32, f32),
    pub throw: Throw,
    pub pieces: Vec<Piece>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Throw {
    pub out: f32,
    pub up: f32,
    pub blow: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub look: String,
    pub at: (f32, f32),
    pub size: f32,
    #[serde(default)]
    pub turn: f32,
}

struct Prop;
impl ContentKind for Prop {
    const SCHEMA: &'static str = "prop_sheet";
    const NOUN: &'static str = "prop sheet";
}

impl Remains {
    fn problems(&self) -> Vec<String> {
        let mut errors = Vec::new();
        let limit = ambition_platformer2d_world::creation::BreakableCreationLimits::default().max_breakables;
        for (look, pack) in &self.remains {
            let positive = |n: f32| n.is_finite() && n > 0.0;
            if !positive(pack.frame.0) || !positive(pack.frame.1) {
                errors.push(format!("{look} needs a positive frame."));
            }
            if pack.pieces.is_empty() || pack.pieces.len() > limit as usize {
                errors.push(format!("{look} needs 1 to {limit} pieces."));
            }
            if ![pack.throw.up, pack.throw.out, pack.throw.blow].into_iter().all(f32::is_finite) {
                errors.push(format!("{look} has a nonfinite throw."));
            }
            let mut seen = BTreeSet::new();
            let mut pending = vec![look];
            while let Some(next) = pending.pop() {
                if !seen.insert(next) { continue; }
                let Some(after) = self.remains.get(next) else { continue };
                for piece in &after.pieces {
                    if piece.look == *look {
                        errors.push(format!("{look} makes itself through {next}."));
                        pending.clear();
                        break;
                    }
                    pending.push(&piece.look);
                }
            }
            for (index, piece) in pack.pieces.iter().enumerate() {
                if !positive(piece.size) || ![piece.at.0, piece.at.1, piece.turn].into_iter().all(f32::is_finite) {
                    errors.push(format!("{look} piece {index} needs a positive size and finite position and turn."));
                }
            }
        }
        errors
    }
}

struct Handler;
impl ContentSchemaHandler for Handler {
    fn check(&self, facet: &FacetSource<'_>, out: &mut FacetOutcome) {
        let data = match facet.parse::<Remains>() {
            Ok(rows) => rows,
            Err(error) => return out.report(error),
        };
        for issue in data.problems() {
            out.report(facet.diagnostic(DiagnosticCode::MalformedSource, issue));
        }
        let id = facet.content_id_in(SCHEMA, "pieces");
        out.define(id.clone(), format!("{data:?}"));
        for (look, pack) in &data.remains {
            let id = facet.content_id_in("break_remains_row", look);
            out.define(id.clone(), String::new());
            out.refer(UnresolvedContentRef::<Prop>::new(look.as_str()).pending(id.clone(), "look"));
            for piece in &pack.pieces {
                out.refer(UnresolvedContentRef::<Prop>::new(piece.look.as_str())
                    .pending(id.clone(), "pieces.look"));
            }
        }
        if !out.failed() { out.lower(data); }
    }
}

pub fn schema() -> SchemaRegistration {
    SchemaRegistration {
        id: SchemaId::new(SCHEMA),
        version: SchemaVersion(1),
        capability: CapabilityId::new(crate::AMBITION_CAPABILITY),
        disposition: RuntimeDisposition::Runtime,
        doc: "The loose props that each look leaves when it breaks.",
        handler: Arc::new(Handler),
    }
}

#[test]
fn a_chain_can_end_in_chips_but_cannot_make_a_parent_again() {
    let row = |look: &str| Packing {
        frame: (4.0, 4.0),
        throw: Throw { up: 1.0, out: 0.0, blow: 0.0 },
        pieces: vec![Piece { at: (2.0, 2.0), size: 2.0, turn: 0.0, look: look.into() }],
    };
    let mut data = Remains::default();
    data.remains.insert("crate".into(), row("box"));
    data.remains.insert("box".into(), row("chip"));
    assert!(data.problems().is_empty());
    data.remains.insert("chip".into(), row("crate"));
    assert!(data.problems().iter().any(|issue| issue.contains("crate")));
    let mut invalid = row("box");
    invalid.frame.1 = 0.0;
    invalid.pieces.resize(33, invalid.pieces[0].clone());
    data.remains.clear();
    data.remains.insert("case".into(), invalid);
    assert_eq!(data.problems().len(), 2);
}
