use bevy::prelude::*;

use crate::*;

/// Everything that belongs to the weapon rather than to the player holding it.
///
/// These are gathered in one place because every one of them is tuned against
/// a particular mesh: swap the mesh and all of them are wrong together. They
/// were global constants while there was only ever one gun.
/// How the trigger behaves. A bolt rifle has one, a carbine has three.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
/// How a weapon answers a held trigger.
///
/// `Single` and `Auto` now do the same thing -- fire for as long as it is
/// held, one round every `fire_rate`. What used to separate them was a
/// switch, and the switch is gone; what separates the guns that carry them is
/// the rate itself, which is 0.125s on an AK and 1.3s on an M24. Both names
/// are kept because they say what the weapon is, and because getting the
/// distinction back means changing this match rather than retyping every
/// weapon.
pub(crate) enum FireMode {
    Single,
    Burst,
    Auto,
}


/// Rounds a burst sends.
pub(crate) const BURST_ROUNDS: u32 = 3;

/// How long after a burst before the next one starts.
///
/// Without it a burst weapon held down is an automatic one: three rounds, no
/// pause, three more. The pause is the whole of what makes it a burst.
pub(crate) const BURST_GAP_SECONDS: f32 = 0.3;

pub(crate) struct WeaponDef {
    pub(crate) name: &'static str,
    pub(crate) mesh_path: &'static str,

    pub(crate) rest_offset: Vec3,
    /// How far the eye sits behind Socket_Aim when sighted: the rear glass on
    /// a scope, the rear sight on irons. The gun is then placed so that point
    /// lands on the camera axis, which is the whole of ads_offset.
    pub(crate) ads_eye_relief: f32,
    pub(crate) ads_speed: AdsSpeed,
    pub(crate) sprint_carry: SprintCarry,
    /// How much of the breathing and tremor the sights show on this weapon.
    ///
    /// Per weapon rather than one number divided by magnification: what the
    /// player sees is the sway times the glass, but how much of it a rifle
    /// shows is also a matter of how it is held, and a 12x hunting scope and a
    /// 24x sniper scope are not braced the same way. One number each says so
    /// directly instead of falling out of an arithmetic nobody can tune.
    pub(crate) hold_ads_fraction: f32,
    /// Metres the weapon slides off the sight line per unit of settling
    /// velocity -- how far it misses before it corrects on. Scaled roughly
    /// against how fast each weapon handles: the one that comes up slowest
    /// also has the most mass to stop.
    pub(crate) ads_settle_miss_m: f32,
    /// Degrees the bore tilts off the sight line per unit of settling
    /// velocity -- how far the sight picture swims while the weapon corrects.
    ///
    /// Scaled against magnification, not mass. The reticle reads the bore, and
    /// a scope multiplies whatever the bore does: the same degree that is a
    /// nudge through irons throws the target out of a 24x view. The weapon
    /// with the most glass needs the smallest number, which is the opposite of
    /// what ads_settle_miss_m wants.
    pub(crate) ads_settle_miss_deg: f32,
    /// What the main camera's field of view is multiplied by while sighted.
    /// This is the whole of the magnification on irons, and only the pull
    /// around the glass on a weapon that has any -- so the better the scope,
    /// the less this has to do.
    pub(crate) aim_fov_multiplier: f32,
    /// How far out the autopilot bothers raising the sights. A scope earns its
    /// slower handling at range; irons do not, so they engage from the hip for
    /// longer.
    pub(crate) autopilot_ads_min_distance: f32,
    /// The furthest the autopilot will open fire from, and the ceiling of the
    /// window it raises the sights in. Keep it above ads_min_distance or the
    /// weapon never aims at all.
    pub(crate) autopilot_engage_range: f32,
    /// Past this it sprints to close. Set near the engage range for a weapon
    /// that has no business closing at all.
    pub(crate) autopilot_sprint_approach_distance: f32,
    /// The same question for a blind approach -- pathing round a corner to
    /// something it cannot see. Shorter than the sighted threshold, since
    /// nothing is being covered while it runs.
    pub(crate) autopilot_sprint_pathing_distance: f32,

    /// Whether a sprint leaves this one in the firing hand alone, muzzle up
    /// beside the head, the way a sidearm or a short gun is actually run
    /// with. A rifle stays in two hands and goes across the body instead --
    /// there is too much of it to swing off one wrist.
    pub(crate) sprint_one_handed: bool,

    /// Whether a weapon with no holo window still shows its mark once the
    /// sights are up.
    ///
    /// It used to claim more than that: the comment here said the weapon
    /// model was taken away while sighted, and nothing anywhere did that --
    /// `GunMeshPart` was only ever read to despawn it on a weapon change.
    /// Nothing takes the weapon off the screen; this only decides whether a
    /// mark is drawn.
    pub(crate) scoped: bool,

/// Which mark this weapon's optic draws. Separate from `holo` and `scoped`,
/// which decide *whether* it shows: a bored AK scope hides its mark on a
/// window test and still draws a PSO, not a dot.
pub(crate) reticle: ReticleKind,

    /// The opening a holographic sight leaves, in the weapon's own frame, or
    /// None for a weapon that has no glass to look through.
    ///
    /// A holo's dot sits at infinity down the bore, so the ray from the eye to
    /// it runs parallel to the bore -- which in this frame is straight down
    /// -Z. That makes the whole visibility question one rectangle test on
    /// where the *eye* falls, with no stencil pass and no second camera: the
    /// dot is there exactly while the eye is inside the tube.
    pub(crate) holo: Option<HoloWindow>,

    pub(crate) sound: WeaponSound,
    /// How long the weapon takes to reload. A fifty round magazine and a five
    /// round bolt gun are not the same job.
    pub(crate) reload_duration: f32,
    /// Multiplies the damage the hitbox it lands on is worth. The hitbox
    /// decides where a shot counts for more; this decides what the weapon
    /// firing it is worth at all.
    pub(crate) damage_scale: f32,
    /// Which falloff table over range this weapon reads. The only thing the
    /// class decides so far, which is why it is a class and not a role: an
    /// M249 is here for its round, not for what it is carried for.
    pub(crate) class: WeaponClass,
    pub(crate) fire_rate: f32,
    pub(crate) magazine: u32,
/// How this weapon fires, and the only way it fires.
///
/// It was a list with a selector on top: most rifles carried auto, burst and
/// single, and a button walked between them. Holding the trigger now does
/// whichever one thing the weapon does -- a single-shot rifle repeats at its
/// own rate, a burst weapon keeps bursting -- so there was nothing left for
/// a list to choose between. Each weapon kept the mode it used to start on.
pub(crate) fire_mode: FireMode,
/// The calibre it feeds on, which is what the reserve count beside the
/// magazine is counting and what a reload draws from.
pub(crate) ammo: crate::ItemKind,
    pub(crate) recoil: Recoil,
}

/// What a weapon is, for the one question that is answered by the kind rather
/// than the weapon: what a shot is worth at the distance it lands.
///
/// Five rows. `Rifle` holds the two light machine guns alongside the assault
/// rifles because they fire the same round at the same ranges, and `Marksman`
/// holds the designated marksman rifles with the bolt guns for the same
/// reason -- a Mini 14 and an M24 are both weapons for shooting a long way.
/// `Shotgun` has one member and the steepest row of all, because here the
/// falloff is the whole model: a single ray carries the shot, so nothing else
/// is going to make buckshot stop working at a hundred metres.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WeaponClass {
    Pistol,
    Smg,
    Shotgun,
    Rifle,
    Marksman,
}

impl WeaponClass {
    /// The table, anchored so that eight out of ten is a whole shot.
    ///
    /// Authored as 8/7/6, 8/8/7, 8/9/9 and 8/3/1 out of ten, then multiplied
    /// through by 1.25 so the eight becomes one. The ratios between every
    /// pair of figures are the ones that were written down; what the anchor
    /// decides is only whether the scale's eight means a whole shot or four
    /// fifths of one. A whole shot, because a headshot is dealt exactly the
    /// zombie's health -- taking a fifth off it would have cost ten weapons,
    /// the AK-47 among them, the one-shot headshot they have today.
    ///
    /// Which is also why the marksman row passes one: nine out of ten on a
    /// scale whose eight is whole is a ninth more than whole.
    pub(crate) fn range_damage(self) -> shared::RangeDamage {
        let (near, mid, far) = match self {
            Self::Pistol | Self::Smg => (1.0, 0.875, 0.75),
            Self::Rifle => (1.0, 1.0, 0.875),
            Self::Marksman => (1.0, 1.125, 1.125),
            Self::Shotgun => (1.0, 0.375, 0.125),
        };
        shared::RangeDamage { near, mid, far }
    }
}

/// How far off a shot can land, by band and by whether the sights are up.
///
/// Written as metres of miss rather than as an angle, because an angle lies
/// about what it will do. A cone of fixed width already misses six times
/// further at 150m than at 25m, for free, by geometry -- so a table of angle
/// multipliers per band compounds with that and the figures stop meaning
/// anything anyone can picture. These are measured at each band's own anchor
/// distance and converted back to an angle there.
///
/// Two things to know about reading the numbers. They are a bound on one
/// axis, so the diagonal corner is 1.41 times further out, and the wander
/// that drives them is a sine -- it spends most of its time away from its
/// peaks, so a typical shot lands about 64% of the figure off. For scale: a
/// zombie's head is 21cm in radius and its chest 18cm.
///
/// What the class actually decides is how fast the cone opens with range,
/// and the one rule is that it may never close: a figure must be at least
/// the previous band's figure scaled by the ratio of their anchors, or a
/// zombie that steps further away becomes easier to hit in absolute terms.
/// That is not a theoretical worry -- the first draft of this table had the
/// rifle at 0.22m at 60m and 0.35m at 150m, which made a target at 61m land
/// 9cm off where one at 59m landed 14cm off. `debug_assert_opens` is why
/// nobody has to notice that again.
pub(crate) struct RangeAccuracy {
    /// Metres of miss at RANGE_ANCHORS, sights up.
    pub(crate) ads: [f32; 3],
    /// The same from the hip.
    pub(crate) hip: [f32; 3],
    /// What being on the move costs this weapon.
    pub(crate) moving: f32,
    /// What a held trigger costs it, at the top of the climb.
    pub(crate) heat: f32,
}

/// Where each band's figures are measured. The first two are the band edges
/// the damage table already uses; the third is not the far band's end -- that
/// is the 200m a ray travels -- but a distance someone might actually fight
/// at, which is what the figure wants to describe.
const RANGE_ANCHORS: [f32; 3] = [shared::RANGE_NEAR_LIMIT, shared::RANGE_MID_LIMIT, 150.0];

impl RangeAccuracy {
    /// The cone half-angle, in radians, for a shot going this far.
    pub(crate) fn at(&self, distance: f32, aiming: bool) -> f32 {
        let band = if distance <= shared::RANGE_NEAR_LIMIT {
            0
        } else if distance <= shared::RANGE_MID_LIMIT {
            1
        } else {
            2
        };
        let miss = if aiming { self.ads[band] } else { self.hip[band] };
        miss / RANGE_ANCHORS[band]
    }

    /// Panics in a debug build on a cone that closes as the target recedes.
    fn debug_assert_opens(&self, name: &str) {
        for row in [&self.ads, &self.hip] {
            for band in 1..3 {
                let before = row[band - 1] / RANGE_ANCHORS[band - 1];
                let after = row[band] / RANGE_ANCHORS[band];
                debug_assert!(
                    after >= before - f32::EPSILON,
                    "{name}: the cone closes between band {} and {band} ({before} to {after} rad)",
                    band - 1
                );
            }
        }
    }
}

impl WeaponClass {
    /// Standing, still, first shot of the magazine. Heat, stance and sprint
    /// multiply on top of this; they are the same for every weapon and were
    /// already tuned.
    pub(crate) fn accuracy(self) -> RangeAccuracy {
        let (accuracy, name) = match self {
            // Exact through the sights, like the rifle: an SMG is shouldered
            // and short, and nothing about it is less accurate than a carbine
            // at the ranges it is used at. From the hip it keeps its own
            // figures, which are the tightest here -- that is what it is for
            // -- and so is the heat, which opens it several times over where
            // the rifle's merely doubles.
            Self::Smg => (
                RangeAccuracy {
                    ads: [0.0, 0.0, 0.05],
                    hip: [0.14, 0.70, 2.20],
                    moving: 1.2,
                    heat: HEAT_SPREAD_GAIN,
                },
                "smg",
            ),
            // Tight up close, sights up or down, and barely troubled by
            // running, which is the whole of what they are for. The cone then
            // opens faster than anything else here: a pistol at 150m should
            // not be a weapon.
            Self::Pistol | Self::Shotgun => (
                RangeAccuracy {
                    ads: [0.10, 0.45, 1.50],
                    hip: [0.14, 0.70, 2.20],
                    moving: 1.2,
                    heat: HEAT_SPREAD_GAIN,
                },
                "pistol/smg/shotgun",
            ),
            // Exact through the sights out to the mid band: what the mark
            // covers is what it hits, and only past 60m does it start to
            // wander, by 5cm at 150m. A held trigger merely doubles that,
            // where every other class is opened several times over -- the
            // rifle is the one meant to be fired in bursts. From the hip it
            // is a different weapon, and moving costs it twice an SMG.
            Self::Rifle => (
                RangeAccuracy {
                    ads: [0.0, 0.0, 0.05],
                    hip: [0.40, 0.96, 2.40],
                    moving: 2.0,
                    heat: 1.0,
                },
                "rifle",
            ),
            // The cone does not open at all: one angle, held from the muzzle
            // to 150m, which is what reaching out means. From the hip it is
            // exactly as bad as a rifle, and standing still matters more to
            // it than to anything else.
            Self::Marksman => (
                RangeAccuracy {
                    ads: [0.06, 0.144, 0.36],
                    hip: [0.40, 0.96, 2.40],
                    moving: 3.0,
                    heat: HEAT_SPREAD_GAIN,
                },
                "marksman",
            ),
        };
        accuracy.debug_assert_opens(name);
        accuracy
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReticleKind {
    /// One lit dot at infinity, as a holographic sight carries.
    Dot,
    /// A wide ring around that dot, as the holographic sight on the rail
    /// carries. The ring is what the eye finds at speed; the dot is what it
    /// aims with once it has.
    HoloRing,
    /// Thick posts tapering to a hairline cross: a hunting scope.
    Duplex,
}

/// The rectangle cut through a holographic sight, in the weapon's own frame.
/// Read off the mesh rather than guessed: these are the bounds the triangles
/// were removed inside.
pub(crate) struct HoloWindow {
    pub(crate) min: Vec2,
    pub(crate) max: Vec2,
}

/// How fast the sights come up, and how fast they go back down. They are
/// not the same number: what the rest pose costs is the distance up, not
/// the distance back.
pub(crate) struct AdsSpeed {
    pub(crate) down: f32,
    pub(crate) up: f32,
}

/// Where a weapon sits when it is being carried rather than held up.
///
/// The offset is in camera space off the rest pose -- x right, y up, -z away.
/// The angles are in the weapon's own, turned about the trigger grip, so yaw
/// swings the muzzle across the body and pitch tips it down.
pub(crate) struct SprintCarry {
    pub(crate) offset: Vec3,
    pub(crate) yaw_deg: f32,
    pub(crate) pitch_deg: f32,
    pub(crate) roll_deg: f32,
}

/// Cut by tools/make_weapon_sounds.sh. The reload is composed against
/// reload_duration, so changing that means re-running the script.
pub(crate) struct WeaponSound {
    pub(crate) fire: &'static str,
    pub(crate) reload: &'static str,
}


/// What a shot does, split by what it moves. The weapon is a child of the
/// camera, so `view` never shifts the gun on screen and `weapon` never moves
/// the aim.
pub(crate) struct Recoil {
    /// How hard the blow lands, on both halves: each value chases the mark a
    /// shot set at this rate. Well above either recovery rate or it reads as
    /// a drift.
    pub(crate) strike_speed: f32,
    pub(crate) view: ViewKick,
    pub(crate) weapon: WeaponKick,
    pub(crate) shock: ShockKick,
}

/// The ring-down a round leaves behind: what shakes, how fast, and for how
/// long. Separate from the two kicks above because it moves nothing -- it is
/// spent and gone before either of them has finished, and leaves the aim
/// exactly where it found it.
///
/// Copied into `FireShock` at the shot rather than read from whatever is in
/// hand when it is sampled: a ring-down belongs to the round that started it,
/// so swapping weapons mid-burst cannot change the shape of a blow already
/// landed.
#[derive(Clone, Copy, Default)]
pub(crate) struct ShockKick {
    /// Peak degrees at the eye. Well under the weapon's: the rifle is struck,
    /// the head only hears about it through a shoulder. Roll carries the most
    /// of the three because it costs no aim -- it does not move where the
    /// barrel points.
    pub(crate) view_pitch_deg: f32,
    pub(crate) view_yaw_deg: f32,
    pub(crate) view_roll_deg: f32,
    /// Peak degrees at the weapon, and metres along its travel. Several times
    /// the eye's: this is the thing the round was fired out of.
    pub(crate) gun_pitch_deg: f32,
    pub(crate) gun_yaw_deg: f32,
    pub(crate) gun_roll_deg: f32,
    pub(crate) gun_shift_m: f32,
    /// Hz, and the one number here with a hard ceiling. At 60fps anything
    /// above about fifteen is sampled fewer than four times a cycle and
    /// aliases into a slow wobble that changes shape with the frame rate.
    /// Heavier calibres sit lower. The three are never harmonics of each
    /// other, or they stay in step and read as one motion along a line
    /// rather than a rattle.
    pub(crate) freq_pitch: f32,
    pub(crate) freq_yaw: f32,
    pub(crate) freq_roll: f32,
    /// How fast the ring-down is spent, as a rate like the others. Matched to
    /// `strike_speed`, which is what keeps the shake inside the blow: a
    /// weapon that takes twice as long to reach the top of its kick needs
    /// half this, or it stops shaking halfway up and the rest of the climb
    /// glides.
    pub(crate) decay: f32,
}

/// What a shot does to the camera: where the player is aiming afterwards.
pub(crate) struct ViewKick {
    /// Radians the aim climbs per shot, and the ceiling a burst stacks to.
    /// The ceiling also sets what bullet spread reads as heat.
    pub(crate) climb_per_shot: f32,
    pub(crate) climb_max: f32,
    /// Radians the aim wanders sideways per shot, sign alternating so it
    /// wobbles rather than drifts -- which is why it needs no ceiling.
    pub(crate) wander_per_shot: f32,
    /// Metres the camera slides along its own back per shot, and the ceiling.
    /// Its own back rather than a levelled one, so a climbing view is shoved
    /// up and back together.
    pub(crate) shove_per_shot: f32,
    pub(crate) shove_max: f32,
    /// How fast the marks above tend back to zero: the aim coming home.
    pub(crate) recover_speed: f32,
    /// How fast the aim rises to meet them. Split off `Recoil::strike_speed`,
    /// which still drives the weapon, because the two are read by different
    /// things: nobody tracks the weapon, and everybody tracks the mark.
    ///
    /// Much above a third of the frame rate and a shot's whole rise lands
    /// inside one frame, so the mark teleports rather than climbs -- there is
    /// no travel to follow, only a new position, and the eye reads that as
    /// the mark having been somewhere the shot was not.
    pub(crate) rise_speed: f32,
}

/// What a shot does to the weapon in the hands: how much it visibly jumps,
/// none of which moves the aim.
pub(crate) struct WeaponKick {
    /// Metres straight back towards the shoulder, and straight up. Plain
    /// translation, no pivot, so they move the whole weapon.
    pub(crate) slide_back: f32,
    pub(crate) lift: f32,
    /// Degrees about the three axes. Pitch turns about the mesh origin, which
    /// sits on the bore at the muzzle -- so it pins the nose and swings the
    /// tail down, rather than lifting the nose. Roll and yaw flip sign per
    /// shot.
    pub(crate) pitch_deg: f32,
    pub(crate) roll_deg: f32,
    pub(crate) yaw_deg: f32,
    /// How fast the weapon settles back after a shot. A rate, like
    /// recover_speed: the kick eases out rather than sliding home at a
    /// constant rate and stopping dead, which is the same curve the sights
    /// come up on.
    pub(crate) settle_speed: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum WeaponId {
    #[default]
    Ak47,
    M4a1,
    M24,
    Ump45,
    Deagle,
}

#[derive(Resource)]
pub(crate) struct ActiveWeapon(pub(crate) WeaponId);

impl Default for ActiveWeapon {
    /// `WEAPON=` picks what the player starts holding, by the same number the
    /// hotkeys use. Tuning a weapon's pose means looking at it, and reaching
    /// it by pressing a key is one thing a screenshot cannot do.
    fn default() -> Self {
        let wanted = std::env::var("WEAPON")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .and_then(|n| WeaponId::ALL.get(n.checked_sub(1)?).copied());
        Self(wanted.unwrap_or_default())
    }
}

impl ActiveWeapon {
    pub(crate) fn def(&self) -> &'static WeaponDef {
        self.0.def()
    }
}

impl WeaponId {
    pub(crate) const ALL: [WeaponId; 5] = [
        WeaponId::Ak47,
        WeaponId::M4a1,
        WeaponId::M24,
        WeaponId::Ump45,
        WeaponId::Deagle,
    ];

    pub(crate) fn index(self) -> usize {
        match self {
            WeaponId::Ak47 => 0,
            WeaponId::M4a1 => 1,
            WeaponId::M24 => 2,
            WeaponId::Ump45 => 3,
            WeaponId::Deagle => 4,
        }
    }

    pub(crate) fn def(self) -> &'static WeaponDef {
        match self {
            WeaponId::Ak47 => &AK47,
            WeaponId::M4a1 => &M4A1,
            WeaponId::M24 => &M24,
            WeaponId::Ump45 => &UMP45,
            WeaponId::Deagle => &DEAGLE,
        }
    }

}

/// Standardised to match the M4: metres, barrel down -Z, origin on the bore at
/// the muzzle. The turn and the millimetres are baked into the asset's root
/// node, so the grips below are the Socket_RearGrip / Socket_FrontGrip the
/// mesh now ships with.
static AK47: WeaponDef = WeaponDef {
    name: "AK-47",
    mesh_path: "models/ak47_scope/mesh/ak47_scope.glb",
    rest_offset: Vec3::new(0.1400, -0.1105, -0.7094),
    ads_eye_relief: 0.11,
    ads_speed: AdsSpeed { down: 8.0, up: 5.5 },
    hold_ads_fraction: 0.192,
    // The carry height is the sum of this and rest_offset.y, because the
    // carry offset rides on the rest pose and that differs per weapon. All
    // three rifles are put on -0.05 so they sit level under the same pose;
    // the AK was five centimetres below the other two.
    sprint_carry: SprintCarry { offset: Vec3::new(-0.05, 0.0605, 0.08), yaw_deg: 30.0, pitch_deg: -14.0, roll_deg: 20.0 },
    ads_settle_miss_m: 0.028,
    ads_settle_miss_deg: 0.5,
    // Irons. The rifle's own optic is a fitted sight now, hidden until the
    // bag puts one back on the rail, so bare this aims down the notch like
    // every other weapon without glass -- 0.525 was the magnification of a
    // scope that is no longer on it.
    aim_fov_multiplier: 0.75,
    autopilot_ads_min_distance: 1.0,
    autopilot_engage_range: 22.0,
    autopilot_sprint_approach_distance: 22.0,
    autopilot_sprint_pathing_distance: 15.0,
    // The floor is half the default, because that is where aim sensitivity,
    // which is default/zoom against a half speed base, comes back out at
    // exactly the hip fire rate.
    sprint_one_handed: false,
    scoped: true,
    // Its own glass is holographic, so it carries the ring, not a bare dot.
    reticle: ReticleKind::HoloRing,
    // The bored aperture, as the rectangle that fits inside it. Magnified or
    // not, the eye still has to be behind the hole: swing hard enough that it
    // is not and the mark goes, the same as the UMP's.
    holo: Some(HoloWindow { min: Vec2::new(-0.0090, 0.0783), max: Vec2::new(0.0090, 0.0943) }),
    sound: WeaponSound { fire: "audio/weapons/ak47_fire.wav", reload: "audio/weapons/ak47_reload.wav" },
    reload_duration: 2.3,
    damage_scale: 1.0,
    class: WeaponClass::Rifle,
    fire_rate: 0.12,
    magazine: 50,
    fire_mode: FireMode::Auto,
    ammo: crate::ItemKind::Ammo762,
    // 7.62: slower, heavier, looser at the top of a burst. Every axis above
    // the M4's.
    recoil: Recoil {
        strike_speed: 60.0,
        view: ViewKick {
            climb_per_shot: 0.0, // ngửa camera lên khi bắn 
            climb_max: 0.09,
            wander_per_shot: 0.008,  //  lắc ngang 
            shove_per_shot: 0.2, // giật lùi cam về sau khi bắn 
            shove_max: 0.3,
            recover_speed: 6.6,
            rise_speed: 20.0,
        },
        weapon: WeaponKick {
            slide_back: 0.14,
            lift: 0.000,
            pitch_deg: 0.6, // độ ngửa đầu khi giật, đã có bù tâm reddot ngửa lên thì vị trí trúng
            // đạn cũng ngửa    
            roll_deg: 0.6,
            yaw_deg: 0.6,  //  lệch lắc ngang khi giật về sau
            settle_speed: 10.0,
        },
        // Low: a heavy round out of a loose action. Spent in 56ms, inside a
        // strike that takes about 50.
        //
        // Amplitudes are around a third of the first pass. At this level the
        // weapon carries the read and the eye barely moves, which is both
        // what was asked for and closer to the thing -- a rifle in the hands
        // visibly judders, the sight picture mostly just loses its edge.
        shock: ShockKick {
            view_pitch_deg: 0.09,
            view_yaw_deg: 0.07,
            view_roll_deg: 0.17,
            gun_pitch_deg: 0.35,
            gun_yaw_deg: 0.26,
            gun_roll_deg: 0.48,
            gun_shift_m: 0.0012,
            freq_pitch: 12.0,
            freq_yaw: 8.5,
            freq_roll: 10.0,
            decay: 25.0,
        },
    },
};

/// No glass: a carry handle and a post, so it marks no scope sockets and the
/// scope view stays off for it.
///
/// rest_offset is anchored on Socket_RearGrip rather than on the origin,
/// because what holds still across a weapon swap is the firing hand. Anchoring
/// on the muzzle threw this 213mm-shorter rifle 208mm from the shoulder.
static M4A1: WeaponDef = WeaponDef {
    name: "M4A1",
    mesh_path: "models/m4a1/mesh/m4a1_rigged.glb",
    rest_offset: Vec3::new(0.1400, -0.1218, -0.626),
    ads_eye_relief: 0.11,
    ads_speed: AdsSpeed { down: 16.0, up: 9.0 },
    hold_ads_fraction: 0.300,
    // Carried 25mm under the other two rather than level with them. Levelling
    // the sum levels the bore, and the bore is not what is looked at: this
    // rifle's rear grip sits 93mm under its bore against the AK's 130mm, so
    // a level bore puts the M4's hand and receiver higher in frame.
    sprint_carry: SprintCarry { offset: Vec3::new(-0.05, 0.0468, 0.08), yaw_deg: 30.0, pitch_deg: -14.0, roll_deg: 20.0 },
    ads_settle_miss_m: 0.014,
    ads_settle_miss_deg: 1.2,
    aim_fov_multiplier: 0.75,
    autopilot_ads_min_distance: 1.0,
    autopilot_engage_range: 22.0,
    autopilot_sprint_approach_distance: 14.0,
    autopilot_sprint_pathing_distance: 9.0,
    // Irons: the scope view never comes on, so these only have to be sane.
    sprint_one_handed: false,
    scoped: false,
    reticle: ReticleKind::Dot,
    holo: None,
    sound: WeaponSound { fire: "audio/weapons/m4a1_fire.wav", reload: "audio/weapons/m4a1_reload.wav" },
    reload_duration: 1.9,
    damage_scale: 0.85,
    class: WeaponClass::Rifle,
    fire_rate: 0.105,
    magazine: 45,
    fire_mode: FireMode::Auto,
    ammo: crate::ItemKind::Ammo556,
    // 5.56: about two thirds the AK's kick, settling faster. Cut by more than
    // a flat ratio because it also fires faster, and matching per shot would
    // have climbed harder for the same trigger hold.
    recoil: Recoil {
        strike_speed: 70.0,
        view: ViewKick {
            climb_per_shot: 0.0080,
            climb_max: 0.068,
            wander_per_shot: 0.0044,
            shove_per_shot: 0.0095,
            shove_max: 0.038,
            recover_speed: 7.4,
            rise_speed: 24.0,
        },
        weapon: WeaponKick {
            slide_back: 0.12,
            lift: 0.0,
            pitch_deg: 0.2,
            roll_deg: 0.8,
            yaw_deg: 0.6,
            settle_speed: 15.0,
        },
        // About two thirds the AK's, pitched higher and gone sooner -- a
        // lighter round, and a faster cyclic rate that would otherwise pile
        // one ring-down on the next.
        shock: ShockKick {
            view_pitch_deg: 0.06,
            view_yaw_deg: 0.05,
            view_roll_deg: 0.11,
            gun_pitch_deg: 0.23,
            gun_yaw_deg: 0.17,
            gun_roll_deg: 0.34,
            gun_shift_m: 0.0008,
            freq_pitch: 14.0,
            freq_yaw: 10.5,
            freq_roll: 12.5,
            decay: 22.0,
        },
    },
};

/// Standardised in Blender on import, where it arrived 29.8m long down +X with
/// non-uniform scale on a nested empty. The barrel radius after scaling came
/// out 10.5mm against the real rifle's 8.5mm, which is the check that the
/// 0.039 factor was right rather than merely plausible.
///
/// A bolt gun: it fires about as often as the others reload, so the recoil can
/// be heavy without a burst ever stacking it.
///
/// Anchored on the bore, not on Socket_RearGrip like the other two. Its grip
/// sits 68mm under the bore against the AK's 130mm, so matching hands dropped
/// the whole rifle 61mm and it read as carried low. A shouldered rifle holds
/// its bore at the eye, not its grip.
static M24: WeaponDef = WeaponDef {
    name: "M24",
    mesh_path: "models/m24/mesh/m24.glb",
    rest_offset: Vec3::new(0.1400, -0.1105, -0.977),
    // Was 0.02, the closest of any weapon here: the eye came right up behind
    // the rear glass and the tube filled the view it was aiming through.
    // 0.10 stands the rifle off about where the AK holds its optic, and the
    // glass sits 55mm further down the tube again, clear of the 100mm near
    // plane either way.
    ads_eye_relief: 0.10,
    ads_speed: AdsSpeed { down: 5.5, up: 2.575 },
    hold_ads_fraction: 0.096,
    sprint_carry: SprintCarry { offset: Vec3::new(-0.05, 0.0605, 0.08), yaw_deg: 30.0, pitch_deg: -14.0, roll_deg: 20.0 },
    ads_settle_miss_m: 0.040,
    ads_settle_miss_deg: 0.3,
    // Irons, for the same reason as the AK: the scope came off into
    // SightId::ScopeM24, which carries the magnification this used to hold.
    // Left at 0.425 the bare rifle zoomed twelve times down an empty
    // receiver, which is not what a rifle without glass does.
    aim_fov_multiplier: 0.75,
    autopilot_ads_min_distance: 3.0,
    autopilot_engage_range: 22.0,
    autopilot_sprint_approach_distance: 55.0,
    autopilot_sprint_pathing_distance: 38.0,
    // Twice the AK at every stop: the glass it carries is the one thing this
    // rifle is for.
    sprint_one_handed: false,
    scoped: true,
    reticle: ReticleKind::Duplex,
    holo: None,
    sound: WeaponSound { fire: "audio/weapons/m24_fire.wav", reload: "audio/weapons/m24_reload.wav" },
    reload_duration: 3.1,
    damage_scale: 3.2,
    class: WeaponClass::Marksman,
    fire_rate: 1.3,
    magazine: 5,
    fire_mode: FireMode::Single,
    ammo: crate::ItemKind::Ammo762,
    recoil: Recoil {
        strike_speed: 28.0,
        view: ViewKick {
            climb_per_shot: 0.055,
            climb_max: 0.200,
            wander_per_shot: 0.012,
            shove_per_shot: 0.4,
            shove_max: 0.925,
            recover_speed: 2.6,
            rise_speed: 10.0,
        },
        weapon: WeaponKick {
            slide_back: 0.07,
            lift: 0.014,
            pitch_deg: 3.0,
            roll_deg: 3.5,
            yaw_deg: 3.0,
            settle_speed: 5.5,
        },
        // One heavy thump rather than a rattle, and the only one that rings
        // long enough to watch. decay 9 against strike_speed 28: this weapon
        // takes twice as long as the AK to reach the top of its kick, so the
        // shake has to last twice as long to cover it. Nothing follows it for
        // 1.3 seconds, so there is no burst to keep tidy.
        shock: ShockKick {
            view_pitch_deg: 0.16,
            view_yaw_deg: 0.11,
            view_roll_deg: 0.27,
            gun_pitch_deg: 0.62,
            gun_yaw_deg: 0.46,
            gun_roll_deg: 0.82,
            gun_shift_m: 0.0020,
            freq_pitch: 9.0,
            freq_yaw: 6.5,
            freq_roll: 7.5,
            decay: 19.0,
        },
    },
};

/// Grip 70mm under the bore, which is the M24's problem rather than the AK's:
/// matching the firing hand to the other two would put this bore 60mm lower
/// than the AK's and it reads as carried at the belly. Anchored on the bore
/// instead, like the M24, with x and z still on the hand -- those two agree
/// across all three of the others to within half a millimetre.
///
/// No scope view: the mesh carries a small optic, but it magnifies about as
/// much as the M4's carry handle, so it goes down the irons path and the
/// scope sockets are left unmarked.
static UMP45: WeaponDef = WeaponDef {
    name: "UMP-45",
    mesh_path: "models/ump45/mesh/ump45.glb",
    // x is not shared with the rifles even though the firing hand is. The
    // offset is absolute and the angle it subtends is not: the AK's muzzle is
    // 0.71m out, so 0.160 puts it 13 degrees off the view axis, while this
    // one is 0.34m out and the same number threw it 26 degrees, half off the
    // right of the screen.
    rest_offset: Vec3::new(0.0700, -0.0900, -0.3375),
    ads_eye_relief: 0.11,
    // Lightest of the five and the shortest: it comes up faster than either
    // carbine and far faster than the bolt gun.
    ads_speed: AdsSpeed { down: 18.0, up: 10.0 },
    hold_ads_fraction: 0.330,
    // Muzzle up rather than across the body, and pitch_deg positive where
    // every rifle's is negative. The lift is small: the angle is what says
    // the weapon is pointed somewhere safe, and raising it as well put the
    // whole gun up by the ear where it covered half the run.
    sprint_carry: SprintCarry { offset: Vec3::new(0.02, 0.05, 0.10), yaw_deg: 16.0, pitch_deg: 52.0, roll_deg: 10.0 },
    // Little mass to stop, so it misses the sight line by less than the
    // carbines; but almost no magnification, so it can afford to swim more.
    ads_settle_miss_m: 0.010,
    ads_settle_miss_deg: 1.4,
    aim_fov_multiplier: 0.80,
    // A submachine gun has no business reaching: it engages close, closes
    // faster than anything else here, and gives up early.
    autopilot_ads_min_distance: 1.0,
    autopilot_engage_range: 22.0,
    autopilot_sprint_approach_distance: 11.0,
    autopilot_sprint_pathing_distance: 7.0,
    sprint_one_handed: true,
    // The hole cut through the glass, inset off the pane's own rim so the rim
    // survives. Not the box below it -- that one has a window too, and
    // cutting it reads as a sight until the eye goes to the glass and finds
    // the view blocked 9mm higher up.
    scoped: false,
    reticle: ReticleKind::HoloRing,
    holo: Some(HoloWindow { min: Vec2::new(-0.0100, 0.0655), max: Vec2::new(0.0110, 0.0805) }),
    sound: WeaponSound { fire: "audio/weapons/ump45_fire.wav", reload: "audio/weapons/ump45_reload.wav" },
    reload_duration: 2.0,
    damage_scale: 0.80,
    class: WeaponClass::Smg,
    fire_rate: 0.10,
    magazine: 35,
    fire_mode: FireMode::Auto,
    ammo: crate::ItemKind::Ammo45,
    // .45 ACP is a heavy, slow round, but the UMP's bolt is built to swallow
    // it: more kick per shot than the M4 and less climb over a burst, because
    // what stacks is the rate and this fires no faster than the AK.
    recoil: Recoil {
        strike_speed: 65.0,
        view: ViewKick {
            climb_per_shot: 0.0075,
            climb_max: 0.075,
            wander_per_shot: 0.0050,
            shove_per_shot: 0.012,
            shove_max: 0.040,
            recover_speed: 7.0,
            rise_speed: 22.0,
        },
        weapon: WeaponKick {
            slide_back: 0.130,
            lift: 0.0,
            pitch_deg: 0.5,
            roll_deg: 0.7,
            yaw_deg: 0.7,
            settle_speed: 20.0,
        },
        shock: ShockKick {
            view_pitch_deg: 0.08,
            view_yaw_deg: 0.06,
            view_roll_deg: 0.15,
            gun_pitch_deg: 0.30,
            gun_yaw_deg: 0.22,
            gun_roll_deg: 0.42,
            gun_shift_m: 0.0010,
            freq_pitch: 13.0,
            freq_yaw: 9.0,
            freq_roll: 11.0,
            decay: 20.0,
        },
    },
};

/// The only handgun, and the only weapon here held at arm's length rather than
/// in the shoulder. Its grip is 36mm under the bore, shallower than anything
/// else, so the bore anchor matters more here than it does on the M24.
///
/// Both hands still go on it. The support hand wraps the firing hand rather
/// than reaching for a handguard, so Socket_FrontGrip sits 40mm below
/// Socket_RearGrip instead of half a metre in front of it.
static DEAGLE: WeaponDef = WeaponDef {
    name: "Desert Eagle",
    mesh_path: "models/deagle/mesh/deagle.glb",
    // Nearest the centre of the five, and the furthest out. A rifle is braced
    // on the right shoulder and lives off to that side; a pistol in two hands
    // comes to the middle of the chest and goes out on the arms.

    rest_offset: Vec3::new(0.0750, -0.0650, -0.42),
    // Furthest eye relief of the five: a pistol's rear sight ends up further
    // from the eye than a carbine's, because the arms set the distance rather
    // than the stock.
    ads_eye_relief: 0.14,
    // Fastest up of anything here. There is nothing to shoulder.
    ads_speed: AdsSpeed { down: 20.0, up: 12.0 },
    // Highest of the five by a wide margin. Two hands and no stock is three
    // points of contact short of a rifle, and the sights show every one of
    // them missing.
    hold_ads_fraction: 0.550,
    sprint_carry: SprintCarry { offset: Vec3::new(0.03, 0.06, 0.12), yaw_deg: 12.0, pitch_deg: 60.0, roll_deg: 8.0 },
    ads_settle_miss_m: 0.008,
    ads_settle_miss_deg: 1.8,
    aim_fov_multiplier: 0.90,
    autopilot_ads_min_distance: 2.0,
    autopilot_engage_range: 18.0,
    autopilot_sprint_approach_distance: 10.0,
    autopilot_sprint_pathing_distance: 6.0,
    sprint_one_handed: true,
    scoped: false,
    reticle: ReticleKind::Dot,
    holo: None,
    sound: WeaponSound { fire: "audio/weapons/deagle_fire.wav", reload: "audio/weapons/deagle_reload.wav" },
    reload_duration: 2.2,
    // Seven rounds of .50 AE. It trades everything else for what each one is
    // worth, which is a little over twice an AK round.
    damage_scale: 2.10,
    class: WeaponClass::Pistol,
    // Semi-automatic: the ceiling is the trigger finger, not the action.
    fire_rate: 0.26,
    magazine: 7,
    fire_mode: FireMode::Single,
    ammo: crate::ItemKind::Ammo45,
    // The hardest kick here, and the slowest recovery. strike_speed below the
    // M24's because this is not braced against anything -- the blow pushes
    // the hands rather than being stopped by a shoulder.
    recoil: Recoil {
        strike_speed: 40.0,
        view: ViewKick {
            climb_per_shot: 0.040,
            climb_max: 0.150,
            wander_per_shot: 0.010,
            shove_per_shot: 0.250,
            shove_max: 0.600,
            recover_speed: 4.0,
            rise_speed: 14.0,
        },
        weapon: WeaponKick {
            slide_back: 0.190,
            lift: 0.016,
            pitch_deg: 4.0,
            roll_deg: 2.0,
            yaw_deg: 1.8,
            settle_speed: 9.0,
        },
        // Lowest frequencies and the longest ring-down of the five, matched to
        // a strike_speed of 40 the way the M24's 9 is matched to 28. Nothing
        // follows for a quarter of a second, so there is no burst to keep out
        // of its way.
        shock: ShockKick {
            view_pitch_deg: 0.28,
            view_yaw_deg: 0.20,
            view_roll_deg: 0.48,
            gun_pitch_deg: 1.10,
            gun_yaw_deg: 0.80,
            gun_roll_deg: 1.50,
            gun_shift_m: 0.0035,
            freq_pitch: 10.0,
            freq_yaw: 7.0,
            freq_roll: 8.0,
            decay: 13.0,
        },
    },
};

/// A weapon asked for from somewhere other than the number keys -- the touch
/// button. `switch_weapon` owns the whole rebuild, so a request goes through
/// it rather than writing `ActiveWeapon` and leaving the mesh behind.
#[derive(Resource, Default)]
pub(crate) struct WeaponSwitchRequest(pub(crate) Option<WeaponId>);

/// Rebuilds the viewmodel for the weapon the player picked.
///
/// The mesh and the IK sockets are both built against one weapon's geometry,
/// so both are thrown away and made again rather than retargeted.
pub(crate) fn switch_weapon(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut active: ResMut<ActiveWeapon>,
    mut request: ResMut<WeaponSwitchRequest>,
    mut magazines: ResMut<crate::inventory::Magazines>,
    loadout: Res<crate::inventory::Loadout>,
    mut gun: Query<(Entity, &mut Gun)>,
    mesh_parts: Query<Entity, With<GunMeshPart>>,
    sockets: Query<Entity, Or<(With<TriggerGripSocket>, With<ForeGripSocket>)>>,
) {
    // The number keys no longer name a weapon. They name a slot, and what is
    // in the slot is the player's business -- select_weapon_slot turns one
    // into the other and puts the answer here.
    let Some(wanted) = request.0.take() else { return };
    if wanted == active.0 {
        return;
    }

    let Ok((gun_entity, mut gun)) = gun.single_mut() else {
        return;
    };
    active.0 = wanted;
    let def = wanted.def();

    gun.base_offset = def.rest_offset;
    // Whatever this weapon was left holding, not a fresh magazine every time:
    // a weapon put away mid-reload comes back with an empty well, and that is
    // the whole cost of changing your mind halfway through one.
    //
    // By slot, not by a search for the weapon: taking one always holds its
    // slot, and both primaries can hold the same weapon -- a search then
    // hands the second of them the first one's magazine.
    let slot = loadout.active;
    let rounds = magazines.draw(slot, wanted, def.magazine);
    gun.ammo = rounds.unwrap_or(0);
    gun.magazine_out = rounds.is_none();
    gun.reload_remaining = 0.0;
    for entity in &mesh_parts {
        commands.entity(entity).despawn();
    }
    // The gun's own sockets are glTF nodes inside the mesh, so the loop above
    // already took them with their root. What is left here is the debug rig,
    // which hangs off the camera instead -- hence try_, for the ones that are
    // normally gone by now.
    for entity in &sockets {
        commands.entity(entity).try_despawn();
    }
    spawn_gun_mesh_parts(&mut commands, &asset_server, &mut materials, gun_entity, def.mesh_path);
    debug!(
        "[weapon] switched to {} in slot {}, {}",
        def.name,
        slot.label(),
        match rounds {
            Some(n) => format!("{n} rounds"),
            None => "no magazine".to_string(),
        },
    );
}

