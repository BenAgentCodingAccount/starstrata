//! Surgery (`docs/design/medical.md`, decision 17): on a patient lying
//! down, an operation on one organ is a few steps, each one use of a
//! tool on them ([`operate`]). The steps run [`SurgeryStep::Incise`],
//! `Clamp`, `Retract`, `Saw` (only for the organs behind bone), the
//! operation's own step (`Mend`, `Extract` or `Implant`), then
//! `Cauterize`. A cautery closes an open patient early.
//!
//! Each step's chance is the surface's (`surgery.ron`) times the tool's,
//! rolled on the game's seeded random numbers; a failed step hurts the
//! organ's part a little and is tried again. The open operation is saved
//! on the patient ([`Operation`]); an organ taken out becomes an item
//! that keeps its damage ([`OrganDamage`]).

mod operate;
pub mod parts;

pub(crate) use operate::operate_with;
pub use operate::{operate, SurgeryRefusal};

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::{Body, Organ};
use crate::game::defs::{Defs, SurgeryDef};
use crate::game::world::Item;

/// One step of an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SurgeryStep {
    /// Cut the skin.
    Incise,
    /// Clamp the bleeders.
    Clamp,
    /// Hold the incision open.
    Retract,
    /// Saw through skull or ribs.
    Saw,
    /// Repair the organ.
    Mend,
    /// Take the organ out.
    Extract,
    /// Put an organ in (holding it).
    Implant,
    /// Close the incision.
    Cauterize,
}

impl SurgeryStep {
    /// Every step, in declaration order.
    pub const ALL: [SurgeryStep; 8] = [
        SurgeryStep::Incise,
        SurgeryStep::Clamp,
        SurgeryStep::Retract,
        SurgeryStep::Saw,
        SurgeryStep::Mend,
        SurgeryStep::Extract,
        SurgeryStep::Implant,
        SurgeryStep::Cauterize,
    ];
}

/// What an operation does to its organ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationKind {
    /// Repair a damaged organ.
    Repair,
    /// Take an organ out.
    Remove,
    /// Put an organ in where one is missing.
    Insert,
    /// Take the organ there out and put another in, in one go.
    Replace,
}

impl OperationKind {
    /// The operation's own steps, between opening and closing.
    pub fn steps(self) -> &'static [SurgeryStep] {
        match self {
            OperationKind::Repair => &[SurgeryStep::Mend],
            OperationKind::Remove => &[SurgeryStep::Extract],
            OperationKind::Insert => &[SurgeryStep::Implant],
            OperationKind::Replace => &[SurgeryStep::Extract, SurgeryStep::Implant],
        }
    }

    /// Whether it puts something in.
    pub fn puts_in(self) -> bool {
        self.steps().contains(&SurgeryStep::Implant)
    }
}

/// An operation under way on a patient: what, on which organ, and how
/// many of its steps are done. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub kind: OperationKind,
    pub organ: Organ,
    pub done: u8,
}

/// An organ out of a body: its damage, in hundredths. Saved; an organ
/// item without one is unhurt.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganDamage(pub u32);

/// The steps of `kind` on `organ`, in order.
pub fn steps(def: &SurgeryDef, kind: OperationKind, organ: Organ) -> Vec<SurgeryStep> {
    use SurgeryStep::*;
    let mut steps = vec![Incise, Clamp, Retract];
    if def.behind_bone.contains(&organ.kind()) {
        steps.push(Saw);
    }
    steps.extend(kind.steps());
    steps.push(Cauterize);
    steps
}

/// What the held item can do to a patient: start an operation, or the
/// next step of the one under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurgeryOption {
    /// The operation to start, or `None` for the next step.
    pub start: Option<(OperationKind, Organ)>,
    /// The step the held item would do.
    pub step: SurgeryStep,
}

/// What the item `held` (by kind) can do to `body`, under the operation
/// `open` if one is under way: start any operation that makes sense (with
/// a cutting tool), or its next step, or close up early (a cautery).
pub fn options(
    defs: &Defs,
    held: Option<&Item>,
    body: &Body,
    open: Option<Operation>,
) -> Vec<SurgeryOption> {
    let Some(held) = held else {
        return Vec::new();
    };
    let tool_steps = defs
        .surgery
        .tool(held.item_type_id)
        .map_or(&[][..], |t| &t.steps[..]);
    let organ_held = defs
        .item(held.item_type_id)
        .and_then(|d| d.organ)
        .map(|o| o.kind);
    let does = |step: SurgeryStep, organ: Organ| match step {
        SurgeryStep::Implant => organ_held == Some(organ.kind()),
        _ => tool_steps.contains(&step),
    };
    let Some(open) = open else {
        if !tool_steps.contains(&SurgeryStep::Incise) {
            return Vec::new();
        }
        return startable(body)
            .into_iter()
            .map(|start| SurgeryOption {
                start: Some(start),
                step: SurgeryStep::Incise,
            })
            .collect();
    };
    let all = steps(&defs.surgery, open.kind, open.organ);
    let Some(&next) = all.get(usize::from(open.done)) else {
        return Vec::new();
    };
    if does(next, open.organ) {
        return vec![SurgeryOption {
            start: None,
            step: next,
        }];
    }
    if tool_steps.contains(&SurgeryStep::Cauterize) {
        return vec![SurgeryOption {
            start: None,
            step: SurgeryStep::Cauterize,
        }];
    }
    Vec::new()
}

/// The operations that make sense on `body`: repair each damaged organ,
/// take out or replace each one there, put in
/// each one missing.
fn startable(body: &Body) -> Vec<(OperationKind, Organ)> {
    let mut out = Vec::new();
    for organ in Organ::ALL {
        if body.is_mended_by_surgery(organ) && body.organ(organ) > 0 {
            out.push((OperationKind::Repair, organ));
        }
    }
    for organ in Organ::ALL {
        if body.is_missing(organ) {
            out.push((OperationKind::Insert, organ));
            continue;
        }
        out.push((OperationKind::Remove, organ));
        // Nobody wakes up with another's brain.
        if organ != Organ::Brain {
            out.push((OperationKind::Replace, organ));
        }
    }
    out
}

/// The operation under way on `patient`, if any.
pub fn open_on(world: &World, patient: Entity) -> Option<Operation> {
    world.get::<Operation>(patient).copied()
}
