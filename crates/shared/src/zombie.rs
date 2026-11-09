
use bevy::prelude::*;
use serde::{Deserialize, Serialize};


#[derive(Component, Default, Serialize, Deserialize)]
#[require(Transform)]
pub struct Zombie;

#[derive(Component, Default)]
pub struct ZombieMotion {
    pub vertical_velocity: f32,
    pub grounded: bool,
    pub moving: bool,
    pub path_recalc_timer: f32,
    pub cached_path_dir: Vec3,
    /// Carried between ticks, like the player's. A corpse that changes
    /// direction instantly reads as a sprite being dragged; one that has to
    /// lean into a turn reads as something with weight.
    pub horizontal_velocity: Vec3,
    /// Radians a second it is turning, signed, smoothed. Read by the parts
    /// that make a turn look like one -- the lean, and how far the hips are
    /// allowed to lead the body.
    pub turn_rate: f32,
}

#[derive(Component, Default)]
pub struct KnockbackVelocity(pub Vec3);

#[derive(Component, Default)]
pub struct ZombieHitboxBones {
    pub head: Option<Entity>,
    pub belly: Option<Entity>,
    pub chest: Option<Entity>,
    pub left_arm: [Option<Entity>; 3],
    pub right_arm: [Option<Entity>; 3],
    pub left_leg: [Option<Entity>; 3],
    pub right_leg: [Option<Entity>; 3],
}

type HitboxSetter = fn(&mut ZombieHitboxBones, Entity);

const CLASSIC_HITBOX_SLOTS: &[(&str, HitboxSetter)] = &[
    ("mixamorig:Head", |b, e| b.head = Some(e)),
    ("mixamorig:Spine", |b, e| b.belly = Some(e)),
    ("mixamorig:Spine2", |b, e| b.chest = Some(e)),
    ("mixamorig:LeftArm", |b, e| b.left_arm[0] = Some(e)),
    ("mixamorig:LeftForeArm", |b, e| b.left_arm[1] = Some(e)),
    ("mixamorig:LeftHand", |b, e| b.left_arm[2] = Some(e)),
    ("mixamorig:RightArm", |b, e| b.right_arm[0] = Some(e)),
    ("mixamorig:RightForeArm", |b, e| b.right_arm[1] = Some(e)),
    ("mixamorig:RightHand", |b, e| b.right_arm[2] = Some(e)),
    ("mixamorig:LeftUpLeg", |b, e| b.left_leg[0] = Some(e)),
    ("mixamorig:LeftLeg", |b, e| b.left_leg[1] = Some(e)),
    ("mixamorig:LeftFoot", |b, e| b.left_leg[2] = Some(e)),
    ("mixamorig:RightUpLeg", |b, e| b.right_leg[0] = Some(e)),
    ("mixamorig:RightLeg", |b, e| b.right_leg[1] = Some(e)),
    ("mixamorig:RightFoot", |b, e| b.right_leg[2] = Some(e)),
];

pub fn zombie_hitbox_bone_slots(kind: ZombieKind) -> &'static [(&'static str, HitboxSetter)] {
    // Every kind is a Mixamo rig with the same bone names, which is the
    // whole reason `fit_zombie_glb.js` rewrites `mixamorig5:` back to
    // `mixamorig:`: a character whose joints miss this table is not shootable
    // and nothing says so.
    let _ = kind;
    CLASSIC_HITBOX_SLOTS
}

pub fn wire_zombie_hitbox_bones(
    child_of: Query<&ChildOf>,
    mut zombies: Query<(&mut ZombieHitboxBones, Option<&ZombieKind>), With<Zombie>>,
    new_names: Query<(Entity, &Name), Added<Name>>,
) {
    for (bone_entity, name) in &new_names {
        let n = name.as_str();

        if !CLASSIC_HITBOX_SLOTS.iter().any(|&(s, _)| s == n) {
            continue;
        }

        let mut current = bone_entity;
        for _ in 0..20 {
            if let Ok((mut bones, kind)) = zombies.get_mut(current) {
                let slots = zombie_hitbox_bone_slots(kind.copied().unwrap_or_default());
                if let Some(&(_, set)) = slots.iter().find(|&&(s, _)| s == n) {
                    set(&mut bones, bone_entity);
                }
                break;
            }
            let Ok(parent) = child_of.get(current) else {
                break;
            };
            current = parent.0;
        }
    }
}

pub const ZOMBIE_ATTACK_INTERVAL: f32 = 1.0;

#[derive(Component)]
pub struct ZombieAttackTimer(pub f32);

impl Default for ZombieAttackTimer {
    fn default() -> Self {
        Self(ZOMBIE_ATTACK_INTERVAL)
    }
}

#[derive(Component, Clone)]
#[component(storage = "SparseSet")]
pub struct Chase;

pub const ZOMBIE_AI_ENABLED: bool = true;

pub const ZOMBIE_CHASE_RANGE: f32 = 60.0;

pub const ZOMBIE_WALK_SPEED: f32 = 1.5;
pub const ZOMBIE_RUN_SPEED: f32 = 3.0;
/// What the crawl clips themselves travel at: 1.13m of ground in 2.97s, read
/// off the hips track before it was flattened. Move the body any faster than
/// the animation is dragging it and the hands cycle on the spot while the
/// zombie slides away from them.
pub const ZOMBIE_CRAWL_SPEED: f32 = 0.4;

/// Read off the pose, so the body can only ever travel at the speed of the
/// clip being drawn on it.
///
/// Distance and health used to decide the speed here while they decided the
/// pose somewhere else, and the two disagreed in both directions: a zombie too
/// hurt to run still covered ground at the running speed, and one dragging
/// itself on one leg did it at eight times what the crawl drags at.
///
/// Idle is the walking speed and not zero. The pose is Idle because the zombie
/// is not moving yet, and a zombie whose speed were zero for that reason could
/// never start.
pub fn zombie_speed_for(pose: ZombiePose) -> f32 {
    zombie_speed_for_kind(pose, ZombieKind::Classic)
}

pub fn zombie_speed_for_kind(pose: ZombiePose, kind: ZombieKind) -> f32 {
    let base = match pose {
        ZombiePose::Run => ZOMBIE_RUN_SPEED,
        ZombiePose::Walk | ZombiePose::Idle => ZOMBIE_WALK_SPEED,
        ZombiePose::Crawl => ZOMBIE_CRAWL_SPEED,
        // Standing still to bite is standing still whatever the kind is.
        ZombiePose::Bite => return 0.0,
    };
    base * kind.stats().speed
}

const ZOMBIE_WORLD_HEIGHT: f32 = 2.0367;

pub const ZOMBIE_RADIUS: f32 = 0.213025;

pub const ZOMBIE_LENGTH: f32 = ZOMBIE_WORLD_HEIGHT - 2.0 * ZOMBIE_RADIUS;

pub const ZOMBIE_OUTER_RADIUS: f32 = ZOMBIE_RADIUS * 4.0;
pub const ZOMBIE_OUTER_HEIGHT: f32 = ZOMBIE_WORLD_HEIGHT;

pub const ZOMBIE_MOVE_RADIUS: f32 = 0.3;

pub const ZOMBIE_PATH: &str = "characters/zombie/mesh/zombie.glb";

pub const ZOMBIE_SOLDIER_PATH: &str = "characters/zombie_soldier/mesh/zombie_soldier.glb";

pub const ZOMBIE_FEMALE_PATH: &str = "characters/zombie_female/mesh/zombie_female.glb";
pub const ZOMBIE_COP_PATH: &str = "characters/zombie_cop/mesh/zombie_cop.glb";
pub const ZOMBIE_PARASITE_PATH: &str = "characters/zombie_parasite/mesh/zombie_parasite.glb";
pub const ZOMBIE_PRISONER_PATH: &str = "characters/zombie_prisoner/mesh/zombie_prisoner.glb";
pub const ZOMBIE_ROMERO_PATH: &str = "characters/zombie_romero/mesh/zombie_romero.glb";

/// Which file a kind's clips come from. Its own, now.
///
/// The soldier used to read the classic's, because its own glb carried
/// three clips and the classic beside it had forty-nine. All three are
/// Mixamo now and each was converted with its own copy of the same thirteen
/// animations, so there is nothing left to borrow -- and nothing left that
/// could be borrowed: the three rigs are 65, 72 and 63 bones. The extra
/// ones are a cap and a coat on the soldier, hair and a skirt on the
/// female, and a clip bound to one of those rigs does not fit the others.
pub fn zombie_kind_anim_path(kind: ZombieKind) -> &'static str {
    zombie_kind_mesh_path(kind)
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Serialize, Deserialize)]
pub enum ZombieKind {
    #[default]
    Classic,
    Soldier,
    Female,
    Cop,
    Parasite,
    Prisoner,
    Romero,
}

impl ZombieKind {
    /// Every kind, in declaration order. The tables keyed by kind are arrays
    /// rather than seven-arm matches, and this is what indexes them.
    pub const ALL: [ZombieKind; 7] = [
        ZombieKind::Classic,
        ZombieKind::Soldier,
        ZombieKind::Female,
        ZombieKind::Cop,
        ZombieKind::Parasite,
        ZombieKind::Prisoner,
        ZombieKind::Romero,
    ];

    pub const COUNT: usize = Self::ALL.len();

    pub fn index(self) -> usize {
        self as usize
    }
}

/// How often each kind spawns in the sandbox, in `ZombieKind` order.
///
/// Evenly, except Romero. The female was zero for a long while because her
/// textures cost 192MB decoded for a kind nobody met; the Mixamo rebuild put
/// that at 1.5MB and took the reason away.
///
/// Romero is half because he is 49593 triangles against the 8000 to 14000
/// the rest carry -- a legacy non-PBR character, five times the geometry for
/// no more silhouette. Half as often is what keeps a crowd of them off the
/// phone while still letting him show up.
pub const ZOMBIE_KIND_WEIGHTS: [f32; ZombieKind::COUNT] =
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5];

/// What each kind is, beyond which mesh it wears.
///
/// They were three models and nothing else: same hitbox slots, same health,
/// same speed, and two of the three switched off in the weights above. A
/// wave that can only ask for more of the same zombie can only get harder by
/// getting longer, so the kinds have to differ before a budget is worth
/// spending on them.
///
/// Cost is what a wave's budget pays for one. It is not derived from the
/// other two; it is what the thing is worth to send.
pub struct ZombieKindStats {
    pub health: f32,
    pub speed: f32,
    pub cost: u32,
}

impl ZombieKind {
    pub fn stats(self) -> ZombieKindStats {
        match self {
            // The one the game was built around. The others read as
            // multipliers of it.
            ZombieKind::Classic => ZombieKindStats { health: 1.0, speed: 1.0, cost: 1 },
            // Twice the health at three quarters the pace: something you
            // spend a magazine on while the rest keep coming.
            ZombieKind::Soldier => ZombieKindStats { health: 2.0, speed: 0.75, cost: 3 },
            // Dies to anything and arrives first. Cheap, so a wave that
            // spends on these sends a great many.
            ZombieKind::Female => ZombieKindStats { health: 0.6, speed: 1.35, cost: 1 },
            // Riot gear: slower than the classic and harder to put down, but
            // nothing like the soldier's wall of health.
            ZombieKind::Cop => ZombieKindStats { health: 1.4, speed: 0.9, cost: 2 },
            // The one that arrives before you have finished turning. Lean,
            // quick, and folds to a burst.
            ZombieKind::Parasite => ZombieKindStats { health: 0.7, speed: 1.55, cost: 2 },
            // Unremarkable on purpose: a second body at the classic's price,
            // so a wave can be made wider without being made harder.
            ZombieKind::Prisoner => ZombieKindStats { health: 1.0, speed: 1.1, cost: 1 },
            // The shambler. Slowest and toughest thing in the set, which is
            // what the budget is paying three for.
            ZombieKind::Romero => ZombieKindStats { health: 2.5, speed: 0.6, cost: 3 },
        }
    }
}

pub fn zombie_kind_for_phase(phase: f32, weights: [f32; ZombieKind::COUNT]) -> ZombieKind {
    let total: f32 = weights.iter().sum();
    if total <= 0.0 {
        return ZombieKind::default();
    }
    let target = phase * total;
    let mut cumulative = 0.0;
    for (kind, &weight) in ZombieKind::ALL.into_iter().zip(&weights) {
        cumulative += weight;
        if target < cumulative {
            return kind;
        }
    }
    // Only reachable on a rounding edge at phase == 1.0.
    *ZombieKind::ALL.last().unwrap()
}

impl std::fmt::Display for ZombieKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ZombieKind::Classic => "classic",
            ZombieKind::Soldier => "soldier",
            ZombieKind::Female => "female",
            ZombieKind::Cop => "cop",
            ZombieKind::Parasite => "parasite",
            ZombieKind::Prisoner => "prisoner",
            ZombieKind::Romero => "romero",
        })
    }
}

#[derive(Component, Clone, Copy)]
pub struct ZombieShowcaseClip(pub usize);

pub fn zombie_kind_mesh_path(kind: ZombieKind) -> &'static str {
    match kind {
        ZombieKind::Classic => ZOMBIE_PATH,
        ZombieKind::Soldier => ZOMBIE_SOLDIER_PATH,
        ZombieKind::Female => ZOMBIE_FEMALE_PATH,
        ZombieKind::Cop => ZOMBIE_COP_PATH,
        ZombieKind::Parasite => ZOMBIE_PARASITE_PATH,
        ZombieKind::Prisoner => ZOMBIE_PRISONER_PATH,
        ZombieKind::Romero => ZOMBIE_ROMERO_PATH,
    }
}

/// The same thirteen in every file, so the tables below need no match.
///
/// Mixamo's two zombie packs hold thirty-six between them; these are the
/// ones the game dispatches. Bevy reloads the whole file per animation
/// label, so the other twenty-three would be paid for on every load and
/// played never. They stay in `zombie_assets/zombies/_mixamo/*/raw/`.
pub fn zombie_kind_clip_count(_kind: ZombieKind) -> usize {
    13
}

pub const ZOMBIE_LIMP_HEALTH_FRACTION: f32 = 0.6;

#[derive(Component, Default)]
pub struct ZombieWalkVariant(pub Option<AnimationNodeIndex>);

/// Clip indices are positions in the file, and the glTF exporter writes
/// animations in alphabetical order -- not the order they were handed to
/// it. Read off the built files rather than assumed:
///
///   0 bite        4 death_01    8 idle_02    12 walk_limp
///   1 bite_02     5 death_02    9 run
///   2 crawl       6 death_03   10 walk
///   3 crawl_02    7 idle       11 walk_02
pub fn zombie_kind_healthy_walk_clips(_kind: ZombieKind) -> &'static [usize] {
    &[10, 11]
}

/// One only: Mixamo's zombie set has a single dragging walk, the pack's
/// "Creeping Zombie Walk", against two upright ones.
pub fn zombie_kind_limping_walk_clips(_kind: ZombieKind) -> &'static [usize] {
    &[12]
}

/// Clip index, and how long to let it run before physics takes the body.
///
/// These are the clip lengths, so each death plays out in full. Measured from
/// the chest bone, clips 21 to 24 hold the body upright for the first 1.2 to
/// 1.7 seconds, so the fall lands late in the clip either way.
pub fn zombie_kind_death_clips(_kind: ZombieKind) -> &'static [(usize, f32)] {
    // Three, where the Meshy set had eight. Mixamo's whole zombie library
    // holds exactly three clips that end on the floor -- hit and fall back,
    // hit and fall forward, stumble right and fall. The seconds are the
    // clip lengths, read off the built file, so each plays out before
    // physics takes the body.
    &[(4, 2.83), (5, 3.17), (6, 3.87)]
}

/// Spent: the ragdoll itself now runs on for seconds after the clip, so the
/// body has already been still and watchable by the time this is reached.
pub const ZOMBIE_LIE_STILL_SECONDS: f32 = 0.0;

/// Idle, Walk, Run, Crawl, Bite -- in `ZombiePose::clip_slot` order.
pub fn zombie_kind_pose_clips(_kind: ZombieKind) -> [usize; ZombiePose::COUNT] {
    [7, 10, 9, 2, 0]
}

/// A crawl and a faster one. Every kind has both now, so none of them falls
/// back to the pose slot.
pub fn zombie_kind_crawl_clips(_kind: ZombieKind) -> &'static [usize] {
    &[2, 3]
}

pub fn zombie_kind_metal_model_name(kind: ZombieKind) -> &'static str {
    match kind {
        ZombieKind::Classic => "zombie_classic",
        ZombieKind::Soldier => "zombie_soldier",
        ZombieKind::Female => "zombie_female",
        ZombieKind::Cop => "zombie_cop",
        ZombieKind::Parasite => "zombie_parasite",
        ZombieKind::Prisoner => "zombie_prisoner",
        ZombieKind::Romero => "zombie_romero",
    }
}

pub const ZOMBIE_PATH_RECALC_INTERVAL: f32 = 0.8;

pub const ZOMBIE_RETARGET_INTERVAL: f32 = 1.5;

pub const PLAYER_THREAT_PER_SHOT: f32 = 1.0;
pub const PLAYER_THREAT_DECAY_RATE: f32 = 0.5;
pub const ZOMBIE_THREAT_DISTANCE_BONUS: f32 = 8.0;

pub const ZOMBIE_LOAD_BALANCE_PENALTY: f32 = 1.0;

pub const ZOMBIE_STOP_DISTANCE: f32 = 1.2;

#[derive(Component, Default, Clone, Copy, PartialEq, Eq, Debug, Reflect)]
#[reflect(Component)]
pub enum ZombiePose {
    #[default]
    Idle,
    Walk,
    Run,
    Crawl,
    Bite,
}

impl ZombiePose {
    pub const COUNT: usize = 5;

    pub fn clip_slot(self) -> usize {
        match self {
            ZombiePose::Idle => 0,
            ZombiePose::Walk => 1,
            ZombiePose::Run => 2,
            ZombiePose::Crawl => 3,
            ZombiePose::Bite => 4,
        }
    }
}

pub struct ZombieKindAnim {
    pub graph: Handle<AnimationGraph>,
    poses: [AnimationNodeIndex; ZombiePose::COUNT],
    deaths: Vec<(AnimationNodeIndex, f32)>,
    crawls: Vec<AnimationNodeIndex>,
    healthy_walks: Vec<AnimationNodeIndex>,
    limping_walks: Vec<AnimationNodeIndex>,
}

impl ZombieKindAnim {
    pub fn node(&self, pose: ZombiePose) -> AnimationNodeIndex {
        self.poses[pose.clip_slot()]
    }

    pub fn death(&self, seed: usize) -> (AnimationNodeIndex, f32) {
        self.deaths[seed % self.deaths.len()]
    }

    pub fn crawl(&self, seed: usize) -> AnimationNodeIndex {
        if self.crawls.is_empty() {
            return self.poses[ZombiePose::Crawl.clip_slot()];
        }
        self.crawls[seed % self.crawls.len()]
    }

    pub fn walk(&self, seed: usize, health_fraction: f32) -> AnimationNodeIndex {
        let pool = if health_fraction <= ZOMBIE_LIMP_HEALTH_FRACTION {
            &self.limping_walks
        } else {
            &self.healthy_walks
        };
        pool[seed % pool.len()]
    }

    pub fn idle(&self) -> AnimationNodeIndex {
        self.poses[ZombiePose::Idle.clip_slot()]
    }
}

#[derive(Resource)]
pub struct ZombieAnim {
    kinds: [ZombieKindAnim; ZombieKind::COUNT],
}

impl ZombieAnim {
    pub fn slot(&self, kind: ZombieKind) -> &ZombieKindAnim {
        &self.kinds[kind.index()]
    }

    pub fn build(
        graphs: &mut Assets<AnimationGraph>,
        mut load_clip: impl FnMut(ZombieKind, usize) -> Handle<AnimationClip>,
    ) -> Self {
        let mut build_kind = |kind: ZombieKind| {
            let mut graph = AnimationGraph::new();
            let root = graph.root;
            let poses = zombie_kind_pose_clips(kind)
                .map(|index| graph.add_clip(load_clip(kind, index), 1.0, root));
            let deaths = zombie_kind_death_clips(kind)
                .iter()
                .map(|&(index, seconds)| (graph.add_clip(load_clip(kind, index), 1.0, root), seconds))
                .collect();
            let mut add_walks = |clips: &[usize]| -> Vec<AnimationNodeIndex> {
                clips.iter().map(|&index| graph.add_clip(load_clip(kind, index), 1.0, root)).collect()
            };
            let crawls = add_walks(zombie_kind_crawl_clips(kind));
            let healthy_walks = add_walks(zombie_kind_healthy_walk_clips(kind));
            let limping_walks = add_walks(zombie_kind_limping_walk_clips(kind));
            ZombieKindAnim { graph: graphs.add(graph), poses, deaths, crawls, healthy_walks, limping_walks }
        };
        Self { kinds: ZombieKind::ALL.map(&mut build_kind) }
    }
}

/// Below this a zombie is too far gone to run, and walks the rest of the way.
pub const ZOMBIE_NO_RUN_HEALTH_FRACTION: f32 = 0.35;

pub const ZOMBIE_RUN_DISTANCE: f32 = 20.0;

/// There is a zombie body here, alive or not.
///
/// `Zombie` is removed the moment one dies -- it has to be, or a corpse would
/// still be chased, shot at and counted. The renderer asks a different
/// question: it wants the mesh drawn right through the death clip and the
/// ragdoll, up to the moment the body is taken away, so it asks this
/// instead.
#[derive(Component)]
pub struct ZombieBody;

#[derive(Component)]
pub struct ZombieAnimationPlayer(pub Entity);

pub fn find_animation_root(entity: Entity, child_of: &Query<&ChildOf>, is_root: impl Fn(Entity) -> bool) -> Option<Entity> {
    let mut current = entity;
    for _ in 0..20 {
        if is_root(current) {
            return Some(current);
        }
        current = child_of.get(current).ok()?.0;
    }
    None
}

/// Crawling is for a zombie that has lost a leg, not one that is merely hurt.
/// Being hurt costs it the run instead: it keeps walking, slower to arrive,
/// still upright.
pub fn zombie_pose_for(distance: f32, health_fraction: f32, moving: bool, lost_a_leg: bool) -> ZombiePose {
    if distance <= ZOMBIE_STOP_DISTANCE {
        ZombiePose::Bite
    } else if lost_a_leg {
        ZombiePose::Crawl
    } else if moving && distance <= ZOMBIE_RUN_DISTANCE && health_fraction > ZOMBIE_NO_RUN_HEALTH_FRACTION {
        ZombiePose::Run
    } else if moving {
        ZombiePose::Walk
    } else {
        ZombiePose::Idle
    }
}

pub const ZOMBIE_REST_HEIGHT: f32 = ZOMBIE_RADIUS + ZOMBIE_LENGTH / 2.0;
pub const ZOMBIE_AVOID_PROBE_DISTANCE: f32 = 2.5;
pub const ZOMBIE_AVOID_ANGLES_DEG: [f32; 6] = [25.0, -25.0, 50.0, -50.0, 80.0, -80.0];
pub const ZOMBIE_SEPARATION_RADIUS: f32 = 1.1;
pub const ZOMBIE_SEPARATION_STRENGTH: f32 = 1.2;

/// Slower to get going and slower to stop than the player, which is most of
/// what separates something shambling from something sprinting. Friction is
/// low enough that a turn carries it wide rather than pivoting on the spot.
pub const ZOMBIE_ACCEL: f32 = 5.0;
pub const ZOMBIE_FRICTION: f32 = 4.0;
pub const KNOCKBACK_DECAY_RATE: f32 = 6.0;

/// How fast it can turn, standing still and at a full run.
///
/// One number for both was a compromise that served neither: a zombie stood
/// still took a second to come about, and one at a sprint pivoted on the
/// spot like a turret. Something with weight turns quickly when it has none
/// to carry and swings wide when it does.
/// The one rate that used to serve every speed, kept for the switch that
/// turns the scaling off.
pub const ZOMBIE_TURN_RATE_FLAT_DEG: f32 = 180.0;
pub const ZOMBIE_TURN_RATE_STANDING_DEG: f32 = 400.0;
pub const ZOMBIE_TURN_RATE_RUNNING_DEG: f32 = 130.0;

/// How fast the smoothed turn rate catches up with the real one. The lean
/// rides this, and a lean that snaps is worse than no lean.
pub const ZOMBIE_TURN_SMOOTHING: f32 = 7.0;

pub fn zombie_turn_rate_deg(speed: f32, top_speed: f32) -> f32 {
    let t = (speed / top_speed.max(0.001)).clamp(0.0, 1.0);
    ZOMBIE_TURN_RATE_STANDING_DEG
        + (ZOMBIE_TURN_RATE_RUNNING_DEG - ZOMBIE_TURN_RATE_STANDING_DEG) * t
}

#[derive(Event, Clone, Copy, Serialize, Deserialize, Default)]
pub struct SpawnMoreZombies;

#[derive(Event, Clone, Copy, Serialize, Deserialize)]
pub struct SetZombieCount(pub u32);

#[derive(Event, Clone, Copy, Serialize, Deserialize, Default)]
pub struct ClearAllZombies;

#[derive(Event, Clone, Copy, Serialize, Deserialize)]
pub struct SetAutoMaintainZombies(pub bool);

#[derive(Event, Clone, Copy, Serialize, Deserialize)]
pub struct SetFreezeZombies(pub bool);

pub const ZOMBIE_RESPAWN_DELAY: f32 = 1.0;

pub const KNOCKBACK_FORCE: f32 = 4.375;
