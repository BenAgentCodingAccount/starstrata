//! What someone can tell of a body without an analyzer
//! ([`GameEngine::condition_of`]): how bad each part looks, and what its
//! owner feels. Levels and feelings only, which a viewport puts into words;
//! what hurts inside (organs, poison) shows by how it feels, never by name.

use bevy_ecs::entity::Entity;

use crate::game::defs::Boost;
use crate::game::engine::GameEngine;
use crate::game::medical::chemistry::overdosed;
use crate::game::medical::hunger::Appetite;
use crate::game::medical::{Body, BodyPart, Organ, Stage};

use super::scan::Level;

/// How one part looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartCondition {
    pub part: BodyPart,
    /// 0 none, then 1 to 4 by quarters of the most it takes.
    pub brute: Level,
    pub burn: Level,
    /// 0 none, 1 one that will clot, 2 one that won't, 3 a heavy one.
    pub bleeding: Level,
    pub missing: bool,
    /// The made limb there, by name.
    pub fitted: Option<String>,
}

impl PartCondition {
    /// Nothing wrong with it.
    pub fn is_fine(&self) -> bool {
        self.brute + self.burn + self.bleeding == 0 && !self.missing
    }
}

/// What someone notices, of themselves or of another. The [`Level`]s go from
/// 1, a little.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Feeling {
    Dead,
    /// Too hurt to stay awake.
    Fading,
    /// From wounds: 1 to 3.
    Pain(Level),
    /// Short of blood: 1 to 3.
    Faint(Level),
    /// Short of breath: 1 to 3.
    Breathless(Level),
    /// Poison, or a liver that lets it build up: 1 to 3.
    Sick(Level),
    Headache,
    Dim,
    WeakHeart,
    Cramps,
    /// Too much of a medicine.
    Shaking,
    WornOut,
    Hungry(Level),
    Energetic,
    Mending,
    Steady,
}

impl Feeling {
    /// Whether anyone looking on can tell, too.
    fn shows(self) -> bool {
        use Feeling::*;
        matches!(self, Dead | Fading | Faint(_) | Shaking)
            || matches!(self, Breathless(n) | Sick(n) | Hungry(n) if n > 1)
    }
}

/// How someone is, without an analyzer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionView {
    pub stage: Stage,
    /// Every part, in [`BodyPart::ALL`] order.
    pub parts: Vec<PartCondition>,
    /// The worst first.
    pub feelings: Vec<Feeling>,
}

/// `n` in quarters of `most`, from 1.
fn quarters(n: u32, most: u32) -> Level {
    match n {
        0 => 0,
        _ => (u64::from(n) * 4 / u64::from(most.max(1))).min(3) as Level + 1,
    }
}

/// How many of `steps` `n` reaches.
fn reached(n: u32, steps: [u32; 3]) -> Level {
    steps.iter().filter(|&&s| n >= s).count() as Level
}

impl GameEngine {
    /// How the body of `who` is by looks and, if it is their `own` they are
    /// asking about, by feel.
    pub fn condition_of(&self, who: Entity, own: bool) -> Option<ConditionView> {
        let body = self.ecs.get::<Body>(who)?;
        let def = &self.defs().medical;
        let parts = BodyPart::ALL.map(|part| {
            let most = def.part(part).max_damage;
            let harm = body.part(part);
            let bleed = body.bleeding[part.index()];
            let socket = part.socket().map(|o| body.socket(o));
            PartCondition {
                part,
                brute: quarters(harm.brute, most),
                burn: quarters(harm.burn, most),
                bleeding: reached(
                    bleed,
                    [1, def.bleed.clot_below, def.bleed.max_per_part * 2 / 3],
                ),
                missing: socket.is_some_and(|s| s.is_none()),
                fitted: socket
                    .flatten()
                    .and_then(|p| p.ware)
                    .map(|w| w.name(&self.ecs)),
            }
        });
        let mut feelings = self.feelings(who, body);
        feelings.retain(|f| own || f.shows());
        Some(ConditionView {
            stage: body.stage(def),
            parts: parts.into(),
            feelings,
        })
    }

    fn feelings(&self, who: Entity, body: &Body) -> Vec<Feeling> {
        use Feeling::*;
        let def = &self.defs().medical;
        let stage = body.stage(def);
        if stage == Stage::Dead {
            return vec![Dead];
        }
        let works = |organ| body.works(def, organ);
        let wounds: u32 = body.parts.iter().map(|p| p.total()).sum();
        let blood = &def.blood;
        let short = blood.normal - body.blood(def);
        let faint = [
            (blood.normal - blood.pale_below) / 2,
            blood.normal - blood.pale_below,
            blood.normal - blood.low.first().map_or(0, |l| l.0),
        ];
        let now = crate::game::medical::exposure::exposure(&self.ecs, self.grids(), who, body);
        let choking = body.oxy.max(if now.breath_ok { 0 } else { 1 });
        let lungs = [(850, 1), (600, 2)].into_iter();
        let lungs = lungs.filter(|&(below, _)| works(Organ::Lungs) < below);
        let breath = lungs.map(|(_, n)| n).max().unwrap_or(0);
        let toxin = reached(body.toxin, [300, 2000, 5000]);
        let liver = Level::from(works(Organ::Liver) < 500);
        let hunger = match body.appetite(def) {
            Appetite::Fed => 0,
            Appetite::Hungry => 1,
            Appetite::Weak => 2,
            Appetite::Starving => 3,
        };
        let hurt = |organ| body.organ_permille(def, organ) < 750;
        let at = |n: Level, feeling: fn(Level) -> Feeling| (n > 0).then(|| feeling(n));
        let on = |is: bool, feeling: Feeling| is.then_some(feeling);
        let boost = body.boost.map(|(boost, _)| match boost {
            Boost::Energy => Energetic,
            Boost::Mending => Mending,
            Boost::Steady => Steady,
        });
        let all = [
            on(stage == Stage::Critical, Fading),
            at(
                reached(wounds, [500, def.health * 3 / 10, def.health * 6 / 10]),
                Pain,
            ),
            at(reached(short, faint), Faint),
            at(reached(choking, [1, 2000, 5000]).max(breath), Breathless),
            at(toxin.max(liver), Sick),
            on(hurt(Organ::Brain), Headache),
            on(body.abilities.sight < 850, Dim),
            on(hurt(Organ::Heart), WeakHeart),
            on(hurt(Organ::Stomach), Cramps),
            on(overdosed(&self.defs().reagents, body), Shaking),
            on(body.stamina >= def.health / 2, WornOut),
            at(hunger, Hungry),
            boost,
        ];
        all.into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::medical::PartDamage;

    #[test]
    fn a_wound_shows_on_its_part_and_what_is_inside_only_by_how_it_feels() {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let fine = engine.condition_of(who, true).unwrap();
        assert!(fine.parts.iter().all(PartCondition::is_fine));
        assert_eq!(fine.feelings, []);

        let def = engine.defs().medical.clone();
        let most = def.part(BodyPart::LeftArm).max_damage;
        let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
        let arm = BodyPart::LeftArm.index();
        body.parts[arm] = PartDamage {
            brute: most * 3 / 5,
            burn: 1,
        };
        body.bleeding[arm] = def.bleed.max_per_part;
        body.toxin = 2500;
        body.organs[Organ::Heart.index()] = def.organ(Organ::Heart).max_damage / 2;
        body.refresh(&def);
        let mine = engine.condition_of(who, true).unwrap();
        let hurt: Vec<_> = mine.parts.iter().filter(|p| !p.is_fine()).collect();
        assert_eq!(hurt.len(), 1);
        assert_eq!((hurt[0].brute, hurt[0].burn, hurt[0].bleeding), (3, 1, 3));
        for want in [Feeling::Sick(2), Feeling::WeakHeart] {
            assert!(mine.feelings.contains(&want), "{:?}", mine.feelings);
        }
        // Someone looking on sees the wound, not the heart.
        let seen = engine.condition_of(who, false).unwrap();
        assert_eq!(seen.parts, mine.parts);
        assert_eq!(seen.feelings, [Feeling::Sick(2)]);
    }

    #[test]
    fn a_lost_limb_is_missing_and_lost_blood_makes_one_faint() {
        let mut engine = GameEngine::new_demo_scene();
        let who = engine.player().unwrap();
        let mut body = engine.ecs.get_mut::<Body>(who).unwrap();
        body.sockets.0[Organ::LeftLeg.index()] = None;
        body.blood_lost = 12_000;
        let view = engine.condition_of(who, true).unwrap();
        let gone = view.parts.iter().filter(|p| p.missing).map(|p| p.part);
        assert_eq!(gone.collect::<Vec<_>>(), [BodyPart::LeftLeg]);
        assert!(view.feelings.contains(&Feeling::Faint(2)));
    }
}
