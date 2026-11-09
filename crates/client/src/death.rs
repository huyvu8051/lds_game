use bevy::prelude::*;

use crate::*;
use shared::{Chase, ZOMBIE_LIE_STILL_SECONDS};

/// How long physics keeps the body.
const RAGDOLL_SECONDS: f32 = 5.0;

/// How long a body lies once the switch for it is on. The shipped constant
/// is zero, which is a choice about pacing rather than about whether the
/// stage exists, so the switch needs a length of its own.
const CORPSE_LINGER_SECONDS: f32 = 6.0;

/// One frame between the kill and physics taking over, so `arm_ragdoll` can
/// capture how fast each bone was already moving.
#[derive(Component)]
pub(crate) struct PlayingDeath;

#[derive(Component)]
pub(crate) struct LyingStill {
    remaining: f32,
}

pub(crate) fn begin_death(commands: &mut Commands, entity: Entity, push: Vec3, hit_at: Vec3) {
    commands
        .entity(entity)
        .remove::<Zombie>()
        .remove::<Chase>()
        .insert((PlayingDeath, DeathClipPlaying, DeathImpulse { push, at: hit_at }));
}

pub(crate) fn death_logging() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("DEATH_LOG").is_ok())
}

pub(crate) fn update_death(
    stages: Res<CorpseStages>,
    mut commands: Commands,
    dying: Query<(Entity, Option<&ZombieHitboxBones>, &Transform), With<PlayingDeath>>,
    globals: Query<&GlobalTransform>,
) {
    for (entity, bones, root) in &dying {
        if death_logging() {
            let chest = bones
                .and_then(|b| b.chest)
                .and_then(|e| globals.get(e).ok())
                .map(|g| g.translation().y - root.translation.y)
                .unwrap_or(f32::NAN);
            info!("[death] id={:?} chest={chest:.3}", entity);
        }
        let mut body = commands.entity(entity);
        body.remove::<PlayingDeath>();
        if stages.ragdoll {
            body.insert(ReadyToRagdoll(RAGDOLL_SECONDS));
        } else {
            // Straight to settled: nothing is going to move it.
            body.insert(CorpseSettled);
        }
    }
}

pub(crate) fn settle_corpse(
    time: Res<Time>,
    stages: Res<CorpseStages>,
    mut commands: Commands,
    newly_settled: Query<Entity, (With<CorpseSettled>, Without<LyingStill>)>,
    mut lying: Query<(Entity, &mut LyingStill)>,
) {
    for entity in &newly_settled {
        let remaining = if stages.linger { CORPSE_LINGER_SECONDS } else { ZOMBIE_LIE_STILL_SECONDS };
        commands.entity(entity).insert(LyingStill { remaining });
    }
    // Nothing takes the body away, so nothing has to count down to it.
    if !stages.remove {
        return;
    }
    for (entity, mut lying) in &mut lying {
        lying.remaining -= time.delta_secs();
        if lying.remaining > 0.0 {
            continue;
        }
        commands.entity(entity).despawn();
    }
}
