use bevy::prelude::*;

use crate::keybinds::Bind;

use crate::{
    load_gltf_scene, ActiveWeapon, AimSocket, Gun, GunMeshPart, WeaponId, WorldAssetRoot,
};

/// A sight that clamps to a rail. Each is a real mesh taken off a weapon
/// that wore one, and each is a step of reach rather than a skin: no
/// magnification, three power, and the M24's glass above it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SightId {
    HoloD,
    Scope3x,
    ScopeM24,
}

pub(crate) struct SightDef {
    pub(crate) name: &'static str,
    pub(crate) mesh_path: &'static str,
    /// How far the eye sits behind the clamp. This is what decides where on
    /// the rail the sight lands: a long scope's clamp has to sit as far
    /// forward of the eye as its eyepiece reaches back.
    pub(crate) eye_back: f32,
    /// How far the line of sight sits above the rail's top face. The weapon
    /// drops by the difference between this and its own iron sight height,
    /// so every sight ends up the same distance under the player's eye.
    pub(crate) eye_rise: f32,
    /// Anchored on the two numbers already shipping: 0.75 is what every
    /// weapon sighting down irons uses, and 0.525 is the AK's four-power
    /// scope. The rest are spaced between and want a balance pass.
    pub(crate) aim_fov_multiplier: f32,
    /// How far down the bore from `Socket_Eye` the glass sits.
    ///
    /// Where the disc goes, and the one number that decides whether the
    /// eyepiece survives. The socket is the rear mouth of the tube, so a
    /// disc left there has the whole eyepiece body in front of it -- and
    /// anything in front of the disc is what the circle takes away. Put it
    /// at the glass instead and the housing the eye is behind stays, which
    /// is the part a shooter sees around the picture.
    pub(crate) window_forward: f32,
    /// The mark this sight draws, if it carries one of its own.
    ///
    /// A scope's crosshair belongs to the scope: bolt the M24's glass to an
    /// AK and what the eye sees through it is still a duplex, not the dot
    /// the AK was drawn with. `None` leaves the weapon's own mark, which is
    /// what a bare rail and a red dot both want.
    pub(crate) reticle: Option<crate::weapon::ReticleKind>,
    /// The sight picture: how much of the opening the eye sees down the tube.
    ///
    /// Short of `window_radius` by the width of the rim a scope always shows,
    /// and the gap between the two is what swells into a crescent when the
    /// eye comes off the axis. Zero leaves the opening clean.
    pub(crate) picture_radius: f32,
    /// How deep the black fades in at the rim of the sight picture.
    ///
    /// The depth test that cuts it is all or nothing, so without this the
    /// picture ends on a hard line. Zero keeps that line.
    pub(crate) picture_feather: f32,
    /// Whether the weapon hides behind this sight's opening.
    ///
    /// True for a tube the eye goes inside. False for a holographic, which
    /// is a pane of glass on a rail -- its opening is only there to cut the
    /// mark when sway carries it off the glass.
    pub(crate) masks_weapon: bool,
    /// The radius of the opening the eye looks through, if this sight has a
    /// tube at all. What the depth disc is cut to.
    pub(crate) window_radius: Option<f32>,
    /// How far the eye sits behind this sight's own glass, overriding the
    /// weapon's.
    ///
    /// Eye relief belongs to the optic, not to what it is bolted to: a tube
    /// holds the eye the same distance back whichever rifle carries it. The
    /// weapon's own number is for the irons it was drawn with, and it only
    /// applies while nothing is fitted -- the same deal `aim_fov_multiplier`
    /// already strikes.
    pub(crate) ads_eye_relief: f32,
}




static HOLO_D: SightDef = SightDef {
    name: "Holographic IV",
    mesh_path: "models/sights/holo_d/holo_d.glb",
    eye_back: 0.023,
    eye_rise: 0.037,
    aim_fov_multiplier: 0.75,
    ads_eye_relief: 0.11,
    masks_weapon: false,
    reticle: Some(crate::weapon::ReticleKind::HoloRing),
    picture_feather: 0.0000,
    picture_radius: 0.0000,
    window_forward: 0.065,
    // The glass measures 13mm off the axis across and 9mm up, and 9 was the
    // honest inscribed circle. It read as the dot being taken away early:
    // a fast swing moves the eye sideways, where there is more glass than
    // the circle was admitting. 11 splits them.
    window_radius: Some(0.011),
};





/// The three-power, which came off the AK bolted to the rifle.
///
/// Its mount is deeper than the holographic's: the sight sits a hand's
/// width above the rail on a bracket that reaches down the receiver's left
/// side, which is how a Soviet side-rail optic mounts.
///
/// Sighted like the M24 rather than looked through like a red dot -- a
/// tube with an eyepiece has a mouth, and a mouth has a rim that goes dark
/// when the eye leaves the axis. The numbers below are that tube's, not the
/// M24's scaled: the eye end's bore measures 12mm across the slices behind
/// the first flare, which is where `window_forward` puts the glass.
///
/// Power is read off the two ends of the range rather than from physics:
/// irons are 0.75 and the AK's optic was called four-power at 0.525, so
/// three sits at 0.60.
static SCOPE_3X: SightDef = SightDef {
    name: "3x scope",
    mesh_path: "models/sights/scope_ak/scope_ak.glb",
    eye_back: 0.057,
    eye_rise: 0.045,
    aim_fov_multiplier: 0.60,
    ads_eye_relief: 0.12,
    masks_weapon: true,
    reticle: Some(crate::weapon::ReticleKind::Duplex),
    picture_feather: 0.0026,
    picture_radius: 0.0105,
    window_forward: 0.025,
    window_radius: Some(0.013),
};

/// The M24's own glass, which the rifle was drawn wearing.
///
/// A hunting scope rather than a military one: 320mm of tube on two rings
/// that sit low, so the line of sight is 30mm over the rail -- lower than
/// every other scope here and closer to a red dot's. The eyepiece reaches
/// 203mm back from the rings, which is what puts the clamp so far forward
/// on the rail.
///
/// Level with the 8x rather than with the rifle it came off: 0.425 is what
/// the M24 carried when the glass was part of its mesh, and through a tube
/// this long it read as less reach than the scope looks like it has.
static SCOPE_M24: SightDef = SightDef {
    name: "M24 scope",
    mesh_path: "models/sights/scope_m24/scope_m24.glb",
    eye_back: 0.203,
    eye_rise: 0.030,
    aim_fov_multiplier: 0.280,
    ads_eye_relief: 0.12,
    masks_weapon: true,
    reticle: Some(crate::weapon::ReticleKind::Duplex),
    picture_feather: 0.0036,
    picture_radius: 0.0155,
    window_forward: 0.073,
    window_radius: Some(0.0185),
};

impl SightId {
    /// The item that is this sight. One each: a sight the player can carry
    /// and a sight the weapon can wear are the same object, so the bag and
    /// the rail cannot disagree about which products exist.
    pub(crate) fn from_item(item: crate::items::ItemKind) -> Option<SightId> {
        use crate::items::ItemKind::*;
        Some(match item {
            HoloWide => SightId::HoloD,
            Scope3x => SightId::Scope3x,
            ScopeM24 => SightId::ScopeM24,
            _ => return None,
        })
    }

    pub(crate) const ALL: [SightId; 3] =
        [SightId::HoloD, SightId::Scope3x, SightId::ScopeM24];

    pub(crate) fn def(self) -> &'static SightDef {
        match self {
            SightId::HoloD => &HOLO_D,
            SightId::Scope3x => &SCOPE_3X,
            SightId::ScopeM24 => &SCOPE_M24,
        }
    }
}

/// What is clamped to the weapon the player is holding, if anything.
///
/// Derived, never authored: the bag's sight socket is what decides, so the
/// screen that fits one and the rail that carries it cannot disagree.
#[derive(Resource, Default)]
pub(crate) struct FittedSight(pub(crate) Option<SightId>);

/// `SIGHT=` fits one on everything the player is carrying, by the same number
/// the cycle key counts through. Checking where a sight sits means looking at
/// it, and a screenshot cannot press a key.
pub(crate) fn sight_from_env() -> Option<crate::items::ItemKind> {
    let id = std::env::var("SIGHT")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .and_then(|n| SightId::ALL.get(n.checked_sub(1)?).copied())?;
    crate::items::ALL_ITEMS
        .iter()
        .copied()
        .find(|item| SightId::from_item(*item) == Some(id))
}

/// The sight a weapon was drawn wearing, split off into a node of its own.
///
/// Hidden, always, so every weapon starts bare and the bag decides what it
/// carries. Kept rather than deleted because hiding is reversible and costs
/// a visibility flag, and because the mesh it holds is the same one the
/// matching attachment is made from -- there is nothing to re-align if it
/// is ever wanted back.
#[derive(Component)]
pub(crate) struct BuiltinSight;

/// The rail a sight clamps to, as a node in the weapon's own mesh.
///
/// Several of these weapons aim down a front post that a rail laid over the
/// receiver hides, so it is drawn only when something is standing on it.
#[derive(Component)]
pub(crate) struct Rail;

/// The two ends of that rail, so a sight can be slid between them.
#[derive(Component)]
pub(crate) struct RailRearSocket;

#[derive(Component)]
pub(crate) struct RailFrontSocket;

/// The weapon's own iron rear sight, parked while a sight is fitted. It keeps
/// the component so the aim point can go back to it.
#[derive(Component)]
pub(crate) struct IronAimSocket;

/// The sight currently standing on the rail, and everything under it.
#[derive(Component)]
pub(crate) struct MountedSight;

/// A surface the eye is meant to look *past* rather than at: the frame around
/// a holographic's glass, or the rear notch of a set of irons.
///
/// Carries how wide the eye is and where it is looking, because those are not
/// the same for the two cases and the renderer has no way to know which it is
/// dealing with. How far into the aim the player has come is applied on top,
/// per frame, by the extractor. See `ExtractedMesh::defocus` in
/// metal_renderer.
///
/// Never a tube's eyepiece: the eye goes *inside* one of those, and what
/// surrounds the glass is the sight picture itself.
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) struct DefocusedHousing {
    pub(crate) pupil: f32,
    pub(crate) focus: f32,
}

/// How wide the eye is taken to be, and where it is looking, for each of the
/// two ways of sighting. Metres.
///
/// Both pupils are wider than a real one, which is deliberate and is doing a
/// job the renderer cannot: a second eye. Shooting with both eyes open, the
/// eye not behind the sight fills in what the sight covers, so a real shooter
/// sees past it further than one eye's aperture explains. A single viewpoint
/// cannot reproduce that, and widening the aperture is the honest stand-in --
/// it moves the same quantity in the same direction.
///
/// The two differ in how far they can be pushed, and the reason is what the
/// obstruction is *for*:
///
/// - Through a holographic, the dot carries the aim and the frame carries
///   nothing. Erasing the frame outright loses no information, so 18mm.
/// - Down irons, the rear notch **is** the aim. Erase it and there is nothing
///   left to line up, so this stays small enough that the notch keeps its
///   shape -- what it should do is open up and go soft, not vanish.
const HOLO_PUPIL: f32 = 0.018;
const HOLO_FOCUS: f32 = 30.0;
/// Five millimetres, which is a real pupil in low light.
///
/// It was twenty for a while, and twenty was right for what it was doing
/// then: only the rear sight was being blurred, and a rear sight is a plate
/// wider than a human aperture can dissolve, so the number had to be pushed
/// past life to get through it.
///
/// Blurring the whole weapon removed the reason. Each point now goes out of
/// focus by its own depth, so the sight gives way while the weapon under it
/// gives way more, and the picture holds together without the fudge. At
/// twenty it does not: the receiver smears up over the sight line and takes
/// the notch with it, and what is left reads as a weapon with no sights.
///
/// Worth keeping as a shape: the unphysical constant was covering for an
/// incomplete model, and completing the model paid it back.
const IRON_PUPIL: f32 = 0.005;

/// `IRON_PUPIL_MM=` overrides it, because this is a number that can only be
/// chosen by looking and a rebuild per guess is the slow way to look.
fn iron_pupil() -> f32 {
    static MM: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *MM.get_or_init(|| {
        std::env::var("IRON_PUPIL_MM")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .map_or(IRON_PUPIL, |mm| mm / 1000.0)
    })
}
/// The front post, which is what a shooter is told to focus on and is the
/// only one of the three things irons ask for that the eye can actually hold.
const IRON_FOCUS: f32 = 0.6;

/// Mesh names that are a weapon's rear iron sight.
///
/// Matched by name because that is the only handle there is: whether the rear
/// sight can be told apart from the receiver is a decision someone made in
/// Blender, and most of these weapons were drawn as one body. The M4's carry
/// handle and the Desert Eagle's slide have it split out; the AK, the SKS and
/// the SVD do not, and for those this simply does nothing.
fn is_rear_sight(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    // Not `builtin_sight`, which is the optic a weapon was drawn wearing and
    // is hidden anyway.
    !name.contains("builtin") && (name.contains("rear_sight") || name.contains("rearsight"))
}

/// Marks whatever the eye is currently meant to look past.
///
/// Two cases and no third: a fitted sight the eye looks through the top of,
/// or no sight at all, which is irons. A tube is neither.
pub(crate) fn mark_defocused_housing(
    mut commands: Commands,
    fitted: Res<FittedSight>,
    mounted: Query<Entity, With<MountedSight>>,
    guns: Query<Entity, With<crate::Gun>>,
    names: Query<&Name>,
    children: Query<&Children>,
    meshes: Query<(), With<Mesh3d>>,
    marked: Query<(Entity, &DefocusedHousing)>,
) {
    let mut wanted: std::collections::HashMap<Entity, DefocusedHousing> = Default::default();
    let mut collect = |root: Entity,
                       want: DefocusedHousing,
                       by_name: bool,
                       wanted: &mut std::collections::HashMap<Entity, DefocusedHousing>| {
        let mut stack = vec![root];
        while let Some(entity) = stack.pop() {
            if let Ok(kids) = children.get(entity) {
                stack.extend(kids.iter());
            }
            if meshes.get(entity).is_err() {
                continue;
            }
            if by_name && !names.get(entity).is_ok_and(|n| is_rear_sight(n.as_str())) {
                continue;
            }
            wanted.insert(entity, want);
        }
    };

    match fitted.0.map(SightId::def) {
        // A pane of glass on a rail: the whole of it is looked past.
        Some(def) if !def.masks_weapon => {
            let want = DefocusedHousing { pupil: HOLO_PUPIL, focus: HOLO_FOCUS };
            for root in &mounted {
                collect(root, want, false, &mut wanted);
            }
        }
        // Irons, and the whole weapon rather than the rear sight alone.
        //
        // Taking only the notch was wrong and looked it: the carry handle
        // around it, the receiver under it, are the same distance from the
        // eye and were left razor sharp beside a sight dissolving into
        // nothing. An eye does not focus on one part of an object.
        //
        // Nothing has to be told how far out of focus to go. The blur comes
        // from moving the camera across the pupil, so it falls out of each
        // point's own depth: the stock by the cheek smears, the front post
        // near the focal plane stays sharp, and the mesh the artist happened
        // to split it into never enters into it. Which is also why this no
        // longer needs a weapon drawn with its sights as separate meshes.
        None => {
            let want = DefocusedHousing { pupil: iron_pupil(), focus: IRON_FOCUS };
            for root in &guns {
                collect(root, want, false, &mut wanted);
            }
        }
        // A tube. Nothing here is looked past.
        _ => {}
    }

    for (entity, want) in &wanted {
        if marked.get(*entity).is_ok_and(|(_, had)| had == want) {
            continue;
        }
        commands.entity(*entity).insert(*want);
    }
    for (entity, _) in &marked {
        if !wanted.contains_key(&entity) {
            commands.entity(entity).remove::<DefocusedHousing>();
        }
    }
}

/// Keeps the sight the fitting ran against, so a weapon swap refits rather
/// than leaving the old one hanging in the air.
#[derive(Component)]
pub(crate) struct FittedFor {
    pub(crate) sight: Option<SightId>,
    /// The weapon it was fitted to. A swap leaves the mounted sight hanging
    /// on the gun entity, which outlives the mesh, so without this it stays
    /// where the last weapon's rail was.
    pub(crate) weapon: WeaponId,
}

const SIGHT_CLAMP_MARGIN: f32 = 0.010;

/// Tags the rail and its ends. `wire_weapon_sockets` handles the sockets the
/// rest of the weapon already had; these are the ones only a railed weapon
/// carries, and the rail itself is a mesh node rather than a socket.
pub(crate) fn wire_rail_nodes(
    mut commands: Commands,
    child_of: Query<&ChildOf>,
    gun: Query<(), With<Gun>>,
    new_names: Query<(Entity, &Name), Added<Name>>,
) {
    for (entity, name) in &new_names {
        let tag = match name.as_str() {
            "rail" => 0,
            "Socket_RailRear" => 1,
            "Socket_RailFront" => 2,
            n if n.starts_with("builtin_sight") => 3,
            _ => continue,
        };
        let mut current = entity;
        let mut under_gun = false;
        for _ in 0..20 {
            if gun.contains(current) {
                under_gun = true;
                break;
            }
            let Ok(parent) = child_of.get(current) else { break };
            current = parent.0;
        }
        if !under_gun {
            continue;
        }
        let mut node = commands.entity(entity);
        match tag {
            0 => node.insert((Rail, Visibility::Hidden)),
            1 => node.insert(RailRearSocket),
            2 => node.insert(RailFrontSocket),
            _ => node.insert((BuiltinSight, Visibility::Hidden)),
        };

    }
}

/// How far the weapon drops at rest to keep the sight line under the eye.
#[derive(Resource, Default)]
pub(crate) struct SightDrop(pub(crate) f32);

/// Spawns the fitted sight on the rail, and moves the aim point onto it.
///
/// Everything that aims reads one `AimSocket`, so handing that component to
/// the sight's own eye is the whole integration: ADS, the holo window test and
/// the sight line all follow without knowing a sight exists.
pub(crate) fn fit_sight(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    fitted: Res<crate::sight_swap::ShownSight>,
    active: Res<ActiveWeapon>,
    mut drop: ResMut<SightDrop>,
    gun: Query<(Entity, &GlobalTransform), With<Gun>>,
    rear: Query<&GlobalTransform, With<RailRearSocket>>,
    front: Query<&GlobalTransform, With<RailFrontSocket>>,
    irons: Query<(Entity, &GlobalTransform), With<IronAimSocket>>,
    mounted: Query<(Entity, &FittedFor), With<MountedSight>>,
) {
    let Ok((gun_entity, gun_global)) = gun.single() else { return };
    let (Ok(rear), Ok(front)) = (rear.single(), front.single()) else {
        // No rail on this weapon: it sights down whatever it was born with.
        drop.0 = 0.0;
        for (entity, _) in &mounted {
            commands.entity(entity).despawn();
        }
        return;
    };
    let Ok((iron_entity, iron_global)) = irons.single() else { return };

    let want = FittedFor { sight: fitted.0, weapon: active.0 };
    let unchanged = mounted.single().is_ok_and(|(_, at)| at.sight == want.sight && at.weapon == want.weapon);

    // All three live in the weapon's own frame, where the bore runs down -Z
    // and up is +Y, so the rail is a line in z and the slide is along it.
    let to_gun = gun_global.affine().inverse();
    let rear = to_gun.transform_point3(rear.translation());
    let front = to_gun.transform_point3(front.translation());
    let iron = to_gun.transform_point3(iron_global.translation());

    // Recomputed every frame rather than once on the change, because a weapon
    // swap keeps the gun entity and swaps the mesh under it: the rail moves
    // without the fitted sight changing at all.
    drop.0 = match fitted.0 {
        Some(sight) => (rear.y + sight.def().eye_rise - iron.y).max(0.0),
        None => 0.0,
    };
    if unchanged {
        return;
    }
    if let Ok((entity, _)) = mounted.single() {
        commands.entity(entity).despawn();
    }
    let Some(sight) = fitted.0 else {
        commands.entity(iron_entity).insert(AimSocket);
        return;
    };
    let def = sight.def();

    // Slide the sight until its own eye lands where the iron rear sight was:
    // that is the distance from the player's eye the weapon is already
    // aligned for. Then keep the clamp on the rail, which is what stops a
    // long scope hanging its foot off the end.
    let wanted = iron.z - def.eye_back;
    let clamp = wanted.clamp(
        front.z.min(rear.z) + SIGHT_CLAMP_MARGIN,
        front.z.max(rear.z) - SIGHT_CLAMP_MARGIN,
    );

    // The sight is authored with its origin on the bottom of its clamp, so
    // placing it is a translation and nothing else.
    commands.spawn((
        Name::new(format!("Sight: {}", def.name)),
        WorldAssetRoot(load_gltf_scene(&asset_server, def.mesh_path, crate::gltf_usages())),
        Transform::from_xyz(0.0, rear.y, clamp),
        GunMeshPart,
        MountedSight,
        want,
        ChildOf(gun_entity),
    ));
    commands.entity(iron_entity).remove::<AimSocket>();
    info!(
        "[sight] {} on {:?}: clamp at {:.0}mm (wanted {:.0}), rail {:.0}..{:.0}, drop {:.1}mm",
        def.name,
        active.0,
        clamp * 1000.0,
        wanted * 1000.0,
        front.z.min(rear.z) * 1000.0,
        front.z.max(rear.z) * 1000.0,
        drop.0 * 1000.0,
    );
}

/// Hands the aim point to the sight's own eye once its mesh has loaded.
///
/// Two frames apart from `fit_sight` on purpose: the glTF scene is spawned
/// asynchronously, so the eye does not exist yet when the sight is placed.
pub(crate) fn wire_sight_eye(
    mut commands: Commands,
    child_of: Query<&ChildOf>,
    mounted: Query<(), With<MountedSight>>,
    new_names: Query<(Entity, &Name), Added<Name>>,
) {
    for (entity, name) in &new_names {
        if name.as_str() != "Socket_Eye" {
            continue;
        }
        let mut current = entity;
        for _ in 0..20 {
            if mounted.contains(current) {
                commands.entity(entity).insert(AimSocket);
                break;
            }
            let Ok(parent) = child_of.get(current) else { break };
            current = parent.0;
        }
    }
}

/// The rail shows only with something standing on it -- and while a sight is
/// on its way to or from it, which is the one time an empty rail is worth
/// looking at.
pub(crate) fn show_rail_with_sight(
    fitted: Res<crate::sight_swap::ShownSight>,
    swap: Res<crate::sight_swap::SightSwap>,
    mut rails: Query<&mut Visibility, With<Rail>>,
) {
    if !fitted.is_changed() && !swap.is_changed() {
        return;
    }
    let shown = if fitted.0.is_some() || swap.running.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut rails {
        *visibility = shown;
    }
}

/// Cycles the sight on the weapon in hand, because tuning where one sits
/// means looking at it and a screenshot cannot press a button.
///
/// On U, not on B. B opens the bag, and sharing it meant every trip into the
/// bag fitted a sight on the way in -- which read as the bag putting back
/// whatever had just been taken off, and was the more confusing for the fact
/// that the attachment is the very mesh that weapon was drawn wearing.
///
/// Writes the bag rather than the fitting: everything else reads the bag, and
/// two writers would have the key and the inventory screen fighting.
pub(crate) fn cycle_fitted_sight(
    keys: Res<ButtonInput<KeyCode>>,
    loadout: Res<crate::inventory::Loadout>,
    mut attachments: ResMut<crate::inventory::Attachments>,
) {
    if !Bind::CycleSight.just_pressed(&keys) {
        return;
    }
    let sights: Vec<crate::items::ItemKind> = crate::items::ALL_ITEMS
        .iter()
        .copied()
        .filter(|item| SightId::from_item(*item).is_some())
        .collect();
    let current = attachments.get(loadout.active, crate::items::AttachSlot::Sight);
    let next = match current {
        None => sights.first().copied(),
        Some(item) => sights
            .iter()
            .position(|k| *k == item)
            .and_then(|at| sights.get(at + 1))
            .copied(),
    };
    attachments.set(loadout.active, crate::items::AttachSlot::Sight, next);
    match next {
        Some(item) => info!("[sight] {}", item.label()),
        None => info!("[sight] irons"),
    }
}

/// Drops the weapon at rest by what the fitted sight added to the sight line.
///
/// `rest_offset` is tuned per weapon so the irons sit a fixed distance under
/// the eye; a sight standing 50mm over the rail would otherwise carry the
/// sight picture that much higher and the weapon would read as held too high.
/// ADS needs none of this -- it is subtracted from the aim socket, which has
/// already moved.
pub(crate) fn drop_weapon_for_sight(
    active: Res<ActiveWeapon>,
    drop: Res<SightDrop>,
    mut gun: Query<&mut Gun>,
) {
    let Ok(mut gun) = gun.single_mut() else { return };
    let wanted = active.def().rest_offset - Vec3::Y * drop.0;
    if gun.base_offset != wanted {
        gun.base_offset = wanted;
    }
}

/// Follows what the bag says is bolted to the weapon in hand.
///
/// The inventory screen already fits and unfits into an `AttachSlot::Sight`
/// socket; this is the one line that was missing between that and the rail.
pub(crate) fn follow_fitted_attachment(
    loadout: Res<crate::inventory::Loadout>,
    attachments: Res<crate::inventory::Attachments>,
    mut fitted: ResMut<FittedSight>,
) {
    if !loadout.is_changed() && !attachments.is_changed() {
        return;
    }
    let wanted = attachments
        .get(loadout.active, crate::items::AttachSlot::Sight)
        .and_then(SightId::from_item);
    if fitted.0 != wanted {
        fitted.0 = wanted;
    }
}
