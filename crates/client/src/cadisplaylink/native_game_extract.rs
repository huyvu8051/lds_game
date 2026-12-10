
use bevy::asset::{AssetId, Assets};
use bevy::camera::visibility::Visibility;
use bevy::camera::{Camera, Projection, RenderTargetInfo};
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut, SystemState};
use bevy::image::Image;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::light::{DirectionalLight, PointLight};
use bevy::mesh::{Mesh, Mesh3d};
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::math::Vec3;
use bevy::transform::components::{GlobalTransform, Transform};
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, BorderColor, ComputedNode, ComputedStackIndex, Display, Node, OverflowAxis, UiGlobalTransform};

use shared::{NetPlayer, Zombie, ZombieKind};
use metal_renderer::snapshot::*;
use metal_renderer::extract::*;

const DEBUG_CIRCLE_SEGMENTS: usize = 24;



#[derive(Resource)]
pub struct ExtractQueries {
    fps_camera: SystemState<Q<'static, 'static, (&'static mut Camera, &'static mut Projection), With<crate::FpsCamera>>>,
    ui_camera: SystemState<Q<'static, 'static, &'static mut Camera, With<bevy::ui::IsDefaultUiCamera>>>,
    window: SystemState<Q<'static, 'static, &'static mut bevy::window::Window, With<bevy::window::PrimaryWindow>>>,
    camera: SystemState<(
        Q<'static, 'static, (&'static GlobalTransform, &'static crate::FpsCamera)>,
        Q<'static, 'static, &'static crate::Gun>,
    )>,
    zombies: SystemState<(
        Q<'static, 'static, (bevy::ecs::entity::Entity, &'static GlobalTransform, Option<&'static ZombieKind>, Option<&'static crate::wounds::ZombieWounds>), With<shared::ZombieBody>>,
        Q<'static, 'static, &'static Children>,
        Q<'static, 'static, &'static SkinnedMesh>,
        Q<'static, 'static, &'static GlobalTransform>,
        Res<'static, Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
    )>,
    remote_players: SystemState<(
        Q<'static, 'static, (bevy::ecs::entity::Entity, &'static GlobalTransform), With<NetPlayer>>,
        Q<'static, 'static, &'static Children>,
        Q<'static, 'static, &'static SkinnedMesh>,
        Q<'static, 'static, &'static GlobalTransform>,
        Res<'static, Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
    )>,
    /// The local player's own body. It is skinned, so the static mesh path
    /// skips it, and the skinned path only ever collected zombies and remote
    /// players -- which is why nobody drew it.
    scope_window: SystemState<(
        Q<'static, 'static, (&'static GlobalTransform, &'static crate::Gun), With<crate::Gun>>,
        Q<'static, 'static, &'static GlobalTransform, (With<crate::AimSocket>, Without<crate::Gun>)>,
        Q<'static, 'static, &'static GlobalTransform, (With<crate::FpsCamera>, Without<crate::Gun>)>,
    )>,
    viewmodel_body: SystemState<(
        Q<'static, 'static, (bevy::ecs::entity::Entity, &'static GlobalTransform), With<crate::ViewmodelBody>>,
        Q<'static, 'static, &'static Children>,
        Q<'static, 'static, &'static SkinnedMesh>,
        Q<'static, 'static, &'static GlobalTransform>,
        Res<'static, Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
    )>,
    point_lights: SystemState<Q<'static, 'static, (&'static PointLight, &'static GlobalTransform)>>,
    sun: SystemState<Q<'static, 'static, (&'static DirectionalLight, &'static GlobalTransform)>>,
    meshes_changed: SystemState<MeshExtractParams<'static, 'static, MeshChanged>>,
    meshes_any: SystemState<MeshExtractParams<'static, 'static, Without<SkinnedMesh>>>,
    meshes_removed: SystemState<bevy::ecs::lifecycle::RemovedComponents<'static, 'static, Mesh3d>>,
    ui_roots: SystemState<Q<'static, 'static, bevy::ecs::entity::Entity, With<crate::NativeUiRoot>>>,
    /// The fitted sight's frame, which the eye looks past rather than at.
    housing: SystemState<Q<'static, 'static, (bevy::ecs::entity::Entity, &'static crate::sight_mount::DefocusedHousing)>>,
    hitboxes: SystemState<(
        Res<'static, crate::ShowHitboxes>,
        Res<'static, crate::graphics_settings::ShowSkeleton>,
        // Corpses too. `Zombie` comes off the moment one dies, so the one
        // body anybody wants to look at -- the one falling -- was the one
        // this never drew.
        Q<
            'static,
            'static,
            (&'static Transform, &'static shared::ZombieHitboxBones),
            bevy::ecs::query::Or<(
                With<Zombie>,
                With<crate::ragdoll::DeathClipPlaying>,
                With<crate::ragdoll::Ragdolling>,
                With<crate::ragdoll::CorpseSettled>,
            )>,
        >,
        Q<'static, 'static, &'static GlobalTransform>,
    )>,
    ui_nodes: SystemState<(
        GenericUiQuery<'static, 'static>,
        Res<'static, Assets<Image>>,
        ResMut<'static, DecodedTextureCache>,
    )>,
}

impl ExtractQueries {
    fn new(world: &mut bevy::ecs::world::World) -> Self {
        world.init_resource::<DecodedTextureCache>();
        Self {
            fps_camera: SystemState::new(world),
            ui_camera: SystemState::new(world),
            window: SystemState::new(world),
            camera: SystemState::new(world),
            zombies: SystemState::new(world),
            remote_players: SystemState::new(world),
            scope_window: SystemState::new(world),
            viewmodel_body: SystemState::new(world),
            point_lights: SystemState::new(world),
            sun: SystemState::new(world),
            meshes_changed: SystemState::new(world),
            meshes_any: SystemState::new(world),
            meshes_removed: SystemState::new(world),
            ui_roots: SystemState::new(world),
            housing: SystemState::new(world),
            hitboxes: SystemState::new(world),
            ui_nodes: SystemState::new(world),
        }
    }
}

fn take_queries(world: &mut bevy::ecs::world::World) -> ExtractQueries {
    match world.remove_resource::<ExtractQueries>() {
        Some(queries) => queries,
        None => ExtractQueries::new(world),
    }
}

pub fn prime_camera_viewport(world: &mut bevy::ecs::world::World, width_pts: f32, height_pts: f32, scale_factor: f32) {
    let mut queries = take_queries(world);
    let mut query = queries.fps_camera.get_mut(world).expect("system param validation failed");
    let (w, h) = (width_pts.max(1.0), height_pts.max(1.0));

    let target_info = || {
        Some(RenderTargetInfo {
            physical_size: bevy::math::UVec2::new((w * scale_factor) as u32, (h * scale_factor) as u32),
            scale_factor,
        })
    };
    if let Ok((mut camera, mut projection)) = query.single_mut() {

        camera.computed.target_info = target_info();
        projection.update(w, h);
        camera.computed.clip_from_view = projection.get_clip_from_view();
    }

    for mut ui_camera in queries.ui_camera.get_mut(world).expect("system param validation failed").iter_mut() {
        ui_camera.computed.target_info = target_info();
    }

    if let Ok(mut window) = queries.window.get_mut(world).expect("system param validation failed").single_mut() {
        window.resolution.set(w, h);
    }
    world.insert_resource(queries);
}


fn find_first_skinned_mesh(
    root: bevy::ecs::entity::Entity,
    children_query: &Query<&Children>,
    skinned_query: &Query<&SkinnedMesh>,
) -> Option<bevy::ecs::entity::Entity> {
    let mut queue = std::collections::VecDeque::from([root]);
    while let Some(entity) = queue.pop_front() {
        if skinned_query.contains(entity) {
            return Some(entity);
        }
        if let Ok(children) = children_query.get(entity) {
            queue.extend(children.iter());
        }
    }
    None
}

/// Generous world sphere around a posed humanoid: the gameplay capsule it is
/// simulated with, plus room for a ragdoll's limbs to swing outside it. Too
/// large only costs a draw the frustum would have rejected; too small pops the
/// actor out of view at the screen edge.
fn actor_bounds(translation: Vec3, height: f32, radius: f32) -> ([f32; 3], f32) {
    const RAGDOLL_MARGIN: f32 = 1.0;
    (
        [translation.x, translation.y + height * 0.5, translation.z],
        height * 0.5 + radius + RAGDOLL_MARGIN,
    )
}

fn joint_matrices_for(
    skinned: &SkinnedMesh,
    globals: &Query<&GlobalTransform>,
    inverse_bindposes_assets: &Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
) -> Vec<[[f32; 4]; 4]> {
    let Some(inverse_bindposes) = inverse_bindposes_assets.get(&skinned.inverse_bindposes) else {
        return Vec::new();
    };
    skinned
        .joints
        .iter()
        .zip(inverse_bindposes.iter())
        .map(|(&joint, inverse_bind)| {
            let world = globals.get(joint).map(GlobalTransform::to_matrix).unwrap_or_default();
            (world * *inverse_bind).to_cols_array_2d()
        })
        .collect()
}

/// The weapon and the hands live on VIEWMODEL_LAYER in the windowed build,
/// which is how its scope camera leaves them out. Nothing carried that across,
/// so the native scope drew the gun inside its own eyepiece.
fn on_viewmodel_layer(layers: Option<&bevy::camera::visibility::RenderLayers>) -> bool {
    on_layer(layers, crate::VIEWMODEL_LAYER)
}


fn on_layer(layers: Option<&bevy::camera::visibility::RenderLayers>, layer: usize) -> bool {
    layers.is_some_and(|l| l.intersects(&bevy::camera::visibility::RenderLayers::layer(layer)))
}

pub fn extract_render_snapshot(
    world: &mut bevy::ecs::world::World,
    geometry_already_uploaded: impl Fn(AssetId<Mesh>) -> bool,
    texture_already_uploaded: impl Fn(AssetId<Image>) -> bool,
) -> RenderSnapshot {
    let mut snapshot = RenderSnapshot::default();

    let mut queries = take_queries(world);
    let fps_fov = {
        // get_mut, not get: the query is declared with &mut because other
        // callers write through it.
        let cameras = queries.fps_camera.get_mut(world).expect("system param validation failed");
        cameras
            .iter()
            .next()
            .and_then(|(_, projection)| match &*projection {
                bevy::camera::Projection::Perspective(p) => Some(p.fov),
                _ => None,
            })
            .unwrap_or(std::f32::consts::FRAC_PI_4)
    };
    let (camera_query, gun_query) = queries.camera.get(world).expect("system param validation failed");
    if let Some((transform, cam)) = camera_query.iter().next() {
        snapshot.camera = Some(CameraSnapshot {
            eye: transform.translation().to_array(),
            rotation: transform.rotation().to_array(),
            yaw: cam.yaw,
            pitch: cam.pitch,
            // The scope camera's fov was already being sent; the main one
            // never was, so the renderer fell back to a hardcoded 60 against
            // this camera's 45.
            fov: fps_fov,
            ads_blend: gun_query.iter().next().map(|g| g.ads_blend).unwrap_or(0.0),
            wall_raise: gun_query.iter().next().map(|g| g.wall_raise).unwrap_or(0.0),
        });
    }

    let (zombie_query, children_query, skinned_mesh_query, joint_globals, inverse_bindposes_assets) =
        queries.zombies.get(world).expect("system param validation failed");
    snapshot.skinned_actors = zombie_query
        .iter()
        .map(|(entity, transform, kind, wounds)| {
            let joint_matrices = find_first_skinned_mesh(entity, &children_query, &skinned_mesh_query)
                .and_then(|mesh_entity| skinned_mesh_query.get(mesh_entity).ok())
                .map(|skinned| joint_matrices_for(skinned, &joint_globals, &inverse_bindposes_assets))
                .unwrap_or_default();
            let transform = transform.compute_transform();
            let (bounds_centre, bounds_radius) = actor_bounds(
                transform.translation,
                shared::ZOMBIE_OUTER_HEIGHT,
                shared::ZOMBIE_OUTER_RADIUS,
            );
            SkinnedRenderState {
                transform,
                joint_matrices,
                model: shared::zombie_kind_metal_model_name(kind.copied().unwrap_or_default()),
                bounds_centre,
                bounds_radius,
                viewmodel: false,
                wounds: wounds.map(|w| w.bind.clone()).unwrap_or_default(),
            }
        })
        .collect();

    // Worked out here rather than in a system, and the one-frame lag is why:
    // a system runs in Update, so it reads transforms propagated at the end
    // of the frame before, while the weapon's own mesh is read right here
    // with this frame's. The disc then trailed the gun by a frame, which
    // leaning or jumping made obvious. Read in the same place as the meshes
    // and it cannot disagree with them.
    let scope_window = {
        let sight = world.get_resource::<crate::sight_mount::FittedSight>().and_then(|f| f.0);
        let camera_eye = snapshot
            .camera
            .as_ref()
            .map(|c| bevy::math::Vec3::from_array(c.eye));
        let radius = sight.and_then(|s| s.def().window_radius);
        let (gun, aim, eye_look) =
            queries.scope_window.get(world).expect("system param validation failed");
        match (radius, gun.single(), aim.single()) {
            (Some(radius), Ok((gun, gun_state)), Ok(glass)) => {
                // The sway comes off both circles, in the camera's frame
                // where it was put on -- and more of it than there is, so
                // what is left runs the other way.
                //
                // The crescent is the two circles sliding across each other,
                // so the sign of what slides them is the sign of which way
                // the shadow swims. Against the mark it reads as depth: the
                // mark sits in the glass and the rim behind it. With the
                // mark it reads as paint.
                let undo = eye_look
                    .single()
                    .map(|look| {
                        let camera = look.rotation();
                        let sway = gun_state.look_sway * crate::SCOPE_SHADOW_SWAY_CUT;
                        camera
                            * bevy::math::Quat::from_rotation_y(-sway.x.to_radians())
                            * bevy::math::Quat::from_rotation_x(-sway.y.to_radians())
                            * camera.inverse()
                    })
                    .unwrap_or(bevy::math::Quat::IDENTITY);
                let forward = undo * (gun.rotation() * bevy::math::Vec3::NEG_Z);
                let ahead = sight.map_or(0.0, |s| s.def().window_forward);
                // The glass swung back about the eye by the same share. Taking
                // it out of the direction alone would leave the opening
                // pointing straight and still travelling.
                let eye = camera_eye.unwrap_or_else(|| glass.translation());
                let glass_at = eye + undo * (glass.translation() - eye);
                let centre = glass_at + forward * ahead;
                // Straight ahead of the eye at the same depth. The opening
                // rides the weapon and this does not, so what sway is left
                // slides one across the other, which is the crescent.
                let picture = eye + forward * (centre - eye).dot(forward);
                Some(metal_renderer::snapshot::ScopeWindow {
                    centre: centre.to_array(),
                    forward: forward.to_array(),
                    radius,
                    picture_centre: picture.to_array(),
                    masks_weapon: sight.is_some_and(|s| s.def().masks_weapon),
                    picture_radius: sight.map_or(0.0, |s| s.def().picture_radius),
                    picture_feather: sight.map_or(0.0, |s| s.def().picture_feather),
                })
            }
            _ => None,
        }
    };

    {
        let (body_query, body_children, body_skinned, body_joints, body_bindposes) =
            queries.viewmodel_body.get(world).expect("system param validation failed");
        snapshot.skinned_actors.extend(body_query.iter().map(|(entity, transform)| {
            let joint_matrices = find_first_skinned_mesh(entity, &body_children, &body_skinned)
                .and_then(|mesh_entity| body_skinned.get(mesh_entity).ok())
                .map(|skinned| joint_matrices_for(skinned, &body_joints, &body_bindposes))
                .unwrap_or_default();
            SkinnedRenderState {
                transform: transform.compute_transform(),
                joint_matrices,
                // Already preloaded: zombie_model_specs registers the player
                // mesh under this name for exactly this.
                model: "soldier",
                // Rides the camera, so a frustum test on it would only ever be
                // a chance to wrongly drop the thing always on screen.
                bounds_centre: [0.0; 3],
                bounds_radius: 0.0,
                // The arms are on the weapon's layer, so the scope's disc
                // cuts them the way it cuts the gun. Nothing else skinned
                // ever is.
                viewmodel: true,
                // Players do not carry wounds; only a zombie is shot here.
                wounds: Vec::new(),
            }
        }));
    }

    const LOCAL_PLAYER_EXCLUSION_RADIUS_XZ: f32 = 1.0;
    let camera_eye_xz = snapshot.camera.as_ref().map(|c| bevy::math::Vec2::new(c.eye[0], c.eye[2]));
    let (remote_query, remote_children_query, remote_skinned_query, remote_joint_globals, remote_inverse_bindposes_assets) =
        queries.remote_players.get(world).expect("system param validation failed");
    snapshot.skinned_actors.extend(
        remote_query
        .iter()
        .map(|(entity, t)| (entity, t.compute_transform()))
        .filter(|(_, t)| match camera_eye_xz {
            Some(eye_xz) => {
                let pos_xz = bevy::math::Vec2::new(t.translation.x, t.translation.z);
                pos_xz.distance(eye_xz) > LOCAL_PLAYER_EXCLUSION_RADIUS_XZ
            }
            None => true,
        })
        .map(|(entity, transform)| {
            let joint_matrices = find_first_skinned_mesh(entity, &remote_children_query, &remote_skinned_query)
                .and_then(|mesh_entity| remote_skinned_query.get(mesh_entity).ok())
                .map(|skinned| joint_matrices_for(skinned, &remote_joint_globals, &remote_inverse_bindposes_assets))
                .unwrap_or_default();

            let (bounds_centre, bounds_radius) = actor_bounds(
                transform.translation,
                shared::PLAYER_REST_HEIGHT * 2.0,
                shared::PLAYER_RADIUS,
            );
            SkinnedRenderState {
                transform, joint_matrices, model: "soldier", bounds_centre, bounds_radius,
                viewmodel: false,
                // Players do not carry wounds; only a zombie is shot here.
                wounds: Vec::new(),
            }
        }),
    );

    let eye = snapshot.camera.as_ref().map(|c| Vec3::from_array(c.eye)).unwrap_or(Vec3::ZERO);
    snapshot.light = queries
        .point_lights
        .get(world)
        .expect("system param validation failed")
        .iter()
        .min_by(|(_, a), (_, b)| {
            a.translation().distance_squared(eye).total_cmp(&b.translation().distance_squared(eye))
        })
        .map(|(light, transform)| {
        let c = light.color.to_srgba();
        LightSnapshot {
            position: transform.translation().to_array(),
            color: [c.red, c.green, c.blue],
            range: light.range,
            // The per-shot falloff is multiplied into this, so dropping it
            // threw away both how bright the flash is and how it fades.
            intensity: light.intensity,
            casts_shadows: light.shadow_maps_enabled,
        }
    });

    snapshot.sun = queries.sun.get(world).expect("system param validation failed").iter().next().map(|(sun, transform)| {
        let c = sun.color.to_srgba();
        SunSnapshot { direction: transform.forward().to_array(), color: [c.red, c.green, c.blue] }
    });

    snapshot.map_msaa_on = world.resource::<crate::MapMsaaOn>().0;
    snapshot.shadow_quality = world.resource::<crate::ShadowQuality>().0;
    snapshot.shadow_dynamic = world.resource::<crate::DynamicShadows>().0;
    snapshot.light_quality = world.resource::<crate::LightQuality>().0;
    snapshot.point_light_quality = world.resource::<crate::PointLightQuality>().0;
    snapshot.render_resolution_scale = world.resource::<crate::RenderResolutionScale>().0;

    let mut cache = world.remove_resource::<StaticMeshCache>().unwrap_or_default();

    for entity in queries
        .meshes_removed
        .get_mut(world)
        .expect("system param validation failed")
        .read()
        .collect::<Vec<_>>()
    {
        if let Some(slot) = cache.slot_of.remove(&entity) {
            cache.release_slot_textures(slot);
            cache.entries[slot].visible = false;
            cache.free_slots.push(slot);
            cache.dirty.push(slot);
        }
        cache.awaiting_textures.remove(&entity);
    }

    // Built once per extraction rather than per mesh: it borrows the atlas
    // and the key has to be computed from world-space positions, which means
    // transforming the mesh -- cheap, but only worth doing for the map.
    let lightmap = world.get_resource::<crate::lightmap::Lightmap>().map(|l| l.by_key.clone());
    // Gathered up front for the same reason the lightmap is: the closure
    // below runs while the mesh query holds the world, so it cannot ask it
    // anything itself.
    //
    // How wide the eye is open follows the aim -- a sight the eye is not
    // behind yet is one the eye is still looking at, and that one is solid --
    // while how wide it opens *to*, and what it focuses on, are properties of
    // the sight and ride on the marker.
    let sighted = world
        .get_resource::<crate::WeaponPose>()
        .map_or(0.0, |pose| pose.sighted.clamp(0.0, 1.0));
    let housings: std::collections::HashMap<
        bevy::ecs::entity::Entity,
        crate::sight_mount::DefocusedHousing,
    > = if sighted > 0.0 {
        let frames = queries.housing.get(world).expect("system param validation failed");
        frames.iter().map(|(entity, want)| (entity, *want)).collect()
    } else {
        Default::default()
    };
    let decorate = |entity: bevy::ecs::entity::Entity,
                    mesh: &mut metal_renderer::snapshot::ExtractedMesh| {
        if let Some(want) = housings.get(&entity) {
            mesh.defocus = want.pupil * sighted;
            mesh.focus = want.focus;
        }
        let Some(atlas) = lightmap.as_ref() else { return };
        if atlas.is_empty() || mesh.positions.is_empty() {
            return;
        }
        let affine = mesh.transform.compute_affine();
        let world_positions: Vec<bevy::math::Vec3> = mesh
            .positions
            .iter()
            .map(|p| affine.transform_point3(bevy::math::Vec3::from_array(*p)))
            .collect();
        let key = crate::lightmap::instance_key(&world_positions, &mesh.indices);
        if let Some(entry) = atlas.get(&key) {
            crate::lightmap::apply(mesh, entry);
        }
    };

    {
        let (mesh_query, meshes, materials, images, mut texture_cache) =
            queries.meshes_changed.get_mut(world).expect("system param validation failed");
        for (entity, mesh3d, material3d, transform, visibility, layers) in mesh_query.iter() {
            store_extracted_mesh(
                &mut cache, entity, mesh3d, material3d, transform, visibility,
                &meshes, &materials, &images, &mut texture_cache,
                &geometry_already_uploaded,
                &texture_already_uploaded,
                on_viewmodel_layer(layers),
                on_layer(layers, crate::RETICLE_LAYER),
                &decorate,
            );
        }
    }

    let retry: Vec<bevy::ecs::entity::Entity> = cache.awaiting_textures.iter().copied().collect();
    if !retry.is_empty() {
        let (mesh_query, meshes, materials, images, mut texture_cache) =
            queries.meshes_any.get_mut(world).expect("system param validation failed");
        for entity in retry {
            let Ok((_, mesh3d, material3d, transform, visibility, layers)) = mesh_query.get(entity)
            else {
                cache.awaiting_textures.remove(&entity);
                continue;
            };
            store_extracted_mesh(
                &mut cache, entity, mesh3d, material3d, transform, visibility,
                &meshes, &materials, &images, &mut texture_cache,
                &geometry_already_uploaded,
                &texture_already_uploaded,
                on_viewmodel_layer(layers),
                on_layer(layers, crate::RETICLE_LAYER),
                &decorate,
            );
        }
    }

    // Exactly the ids no slot names any more, not a set rebuilt over all of
    // them. This used to run on any entity leaving, which during a firefight
    // is almost every frame, to answer a question about assets with a fact
    // about entities.
    if !cache.released_textures.is_empty() {
        let released = std::mem::take(&mut cache.released_textures);
        let mut decoded = world.resource_mut::<DecodedTextureCache>();
        for id in released {
            decoded.0.remove(&id);
        }
    }

    // An entity can be written twice in one extraction -- once by the changed
    // query and again by the awaiting-textures retry -- and the renderer would
    // rebuild its slot for nothing the second time.
    let mut dirty = std::mem::take(&mut cache.dirty);
    dirty.sort_unstable();
    dirty.dedup();
    snapshot.static_mesh_updates =
        dirty.into_iter().map(|slot| (slot, cache.entries[slot].clone())).collect();
    snapshot.static_mesh_slots = cache.entries.len();
    world.insert_resource(cache);

    snapshot.debug_lines = extract_hitbox_lines(world, &mut queries);
    snapshot.scope_window = scope_window;
    snapshot.generic_ui_nodes = extract_generic_ui_nodes(world, &mut queries, &texture_already_uploaded);

    world.insert_resource(queries);
    snapshot
}


fn push_circle(out: &mut Vec<DebugLine>, centre: Vec3, axis_u: Vec3, axis_v: Vec3, radius: f32, color: [f32; 4]) {
    let point = |i: usize| {
        let angle = i as f32 / DEBUG_CIRCLE_SEGMENTS as f32 * std::f32::consts::TAU;
        centre + (axis_u * angle.cos() + axis_v * angle.sin()) * radius
    };
    for i in 0..DEBUG_CIRCLE_SEGMENTS {
        out.push(DebugLine { a: point(i).to_array(), b: point(i + 1).to_array(), color });
    }
}

fn push_sphere(out: &mut Vec<DebugLine>, centre: Vec3, radius: f32, color: [f32; 4]) {
    push_circle(out, centre, Vec3::X, Vec3::Y, radius, color);
    push_circle(out, centre, Vec3::X, Vec3::Z, radius, color);
    push_circle(out, centre, Vec3::Y, Vec3::Z, radius, color);
}

fn ring_axes(direction: Vec3) -> (Vec3, Vec3) {
    let reference = if direction.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
    let u = direction.cross(reference).normalize_or_zero();
    (u, direction.cross(u).normalize_or_zero())
}

fn push_capsule(out: &mut Vec<DebugLine>, a: Vec3, b: Vec3, radius: f32, color: [f32; 4]) {
    let Some(direction) = (b - a).try_normalize() else {
        push_sphere(out, a, radius, color);
        return;
    };
    let (u, v) = ring_axes(direction);
    push_circle(out, a, u, v, radius, color);
    push_circle(out, b, u, v, radius, color);
    for offset in [u, -u, v, -v] {
        out.push(DebugLine { a: (a + offset * radius).to_array(), b: (b + offset * radius).to_array(), color });
    }
    push_sphere(out, a, radius, color);
    push_sphere(out, b, radius, color);
}

fn push_cylinder(out: &mut Vec<DebugLine>, centre: Vec3, radius: f32, half_height: f32, color: [f32; 4]) {
    let top = centre + Vec3::Y * half_height;
    let bottom = centre - Vec3::Y * half_height;
    push_circle(out, top, Vec3::X, Vec3::Z, radius, color);
    push_circle(out, bottom, Vec3::X, Vec3::Z, radius, color);
    for offset in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
        out.push(DebugLine { a: (top + offset * radius).to_array(), b: (bottom + offset * radius).to_array(), color });
    }
}

fn extract_hitbox_lines(world: &mut bevy::ecs::world::World, queries: &mut ExtractQueries) -> Vec<DebugLine> {
    let (show, bones_only, zombies, globals) =
        queries.hitboxes.get(world).expect("system param validation failed");
    if !show.0 && !bones_only.0 {
        return Vec::new();
    }
    let (show, bones_only) = (show.0, bones_only.0);

    const OUTER: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    const HEAD: [f32; 4] = [1.0, 0.2, 0.2, 1.0];
    const TORSO: [f32; 4] = [1.0, 0.8, 0.0, 1.0];
    const LIMB: [f32; 4] = [0.2, 0.6, 1.0, 1.0];
    const JOINT: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
    /// Each bone's own three axes, so an orientation can be read rather
    /// than guessed. Y runs down the limb and is drawn longest; X and Z
    /// cross it, and they are the only thing in the picture that moves when
    /// a limb twists without bending.
    const AXIS_X: [f32; 4] = [1.0, 0.1, 0.8, 1.0];
    const AXIS_Y: [f32; 4] = [1.0, 0.55, 0.0, 1.0];
    const AXIS_Z: [f32; 4] = [0.0, 0.9, 1.0, 1.0];
    const ALONG: f32 = 0.30;
    const ACROSS: f32 = 0.20;
    const STICK: [f32; 4] = [0.55, 0.95, 0.15, 1.0];

    let mut out = Vec::new();
    for (transform, bones) in zombies.iter() {
        let bone_pos = |e: bevy::ecs::entity::Entity| globals.get(e).ok().map(GlobalTransform::translation);
        if show {
        push_cylinder(
            &mut out,
            transform.translation,
            shared::ZOMBIE_OUTER_RADIUS,
            shared::ZOMBIE_OUTER_HEIGHT / 2.0,
            OUTER,
        );

        let mut joints = Vec::new();

        if let Some(head) = bones.head.and_then(bone_pos) {
            push_sphere(&mut out, head, shared::HEAD_HITBOX_RADIUS, HEAD);
            joints.push(head);
        }
        if let (Some(belly), Some(chest)) = (bones.belly.and_then(bone_pos), bones.chest.and_then(bone_pos)) {
            push_capsule(&mut out, belly, chest, shared::TORSO_HITBOX_RADIUS, TORSO);
            joints.push(belly);
            joints.push(chest);
        }
        for chain in [&bones.left_arm, &bones.right_arm, &bones.left_leg, &bones.right_leg] {
            for joint in chain.iter().filter_map(|j| j.and_then(bone_pos)) {
                joints.push(joint);
            }
            for pair in chain.windows(2) {
                if let (Some(a), Some(b)) = (pair[0].and_then(bone_pos), pair[1].and_then(bone_pos)) {
                    push_capsule(&mut out, a, b, shared::LIMB_HITBOX_RADIUS, LIMB);
                }
            }
        }
        for joint in joints {
            push_sphere(&mut out, joint, 0.04, JOINT);
        }
        }

        if !bones_only {
            continue;
        }
        // The stick figure the axes hang off. Without the capsules there is
        // nothing else joining one bone to the next.
        for chain in [&bones.left_arm, &bones.right_arm, &bones.left_leg, &bones.right_leg] {
            for pair in chain.windows(2) {
                if let (Some(a), Some(b)) = (pair[0].and_then(bone_pos), pair[1].and_then(bone_pos)) {
                    out.push(DebugLine { a: a.to_array(), b: b.to_array(), color: STICK });
                }
            }
        }
        for pair in [(bones.belly, bones.chest), (bones.chest, bones.head)] {
            if let (Some(a), Some(b)) = (pair.0.and_then(bone_pos), pair.1.and_then(bone_pos)) {
                out.push(DebugLine { a: a.to_array(), b: b.to_array(), color: STICK });
            }
        }

        // A set of axes out of each bone. A capsule is the same shape all
        // the way round, so a limb that has twisted draws exactly like one
        // that has not; these are the only part of the picture that tells a
        // leg turning from a leg bending.
        let every_bone = bones
            .head
            .into_iter()
            .chain(bones.belly)
            .chain(bones.chest)
            .chain(bones.left_arm.into_iter().flatten())
            .chain(bones.right_arm.into_iter().flatten())
            .chain(bones.left_leg.into_iter().flatten())
            .chain(bones.right_leg.into_iter().flatten());
        for bone in every_bone {
            let Ok(global) = globals.get(bone) else { continue };
            let (at, facing) = (global.translation(), global.rotation());
            for (axis, reach, color) in [
                (Vec3::X, ACROSS, AXIS_X),
                (Vec3::Y, ALONG, AXIS_Y),
                (Vec3::Z, ACROSS, AXIS_Z),
            ] {
                out.push(DebugLine {
                    a: at.to_array(),
                    b: (at + facing * axis * reach).to_array(),
                    color,
                });
            }
        }
    }
    out
}

fn font_size_px(size: FontSize) -> f32 {
    match size {
        FontSize::Px(px) => px,
        viewport_relative => viewport_relative.eval(bevy::math::Vec2::ZERO, 16.0),
    }
}

type GenericUiQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Node,
        &'static ComputedNode,
        &'static ComputedStackIndex,
        &'static UiGlobalTransform,
        Option<&'static Children>,
        Option<&'static BackgroundColor>,
        Option<&'static BorderColor>,
        Option<(&'static Text, &'static TextColor, &'static TextFont)>,
        Option<&'static Visibility>,
        Option<&'static bevy::ui::widget::ImageNode>,
    ),
>;

fn intersect_clip_rect(accumulated: Option<[f32; 4]>, own: [f32; 4]) -> [f32; 4] {
    let Some(a) = accumulated else { return own };
    let x0 = a[0].max(own[0]);
    let y0 = a[1].max(own[1]);
    let x1 = (a[0] + a[2]).min(own[0] + own[2]);
    let y1 = (a[1] + a[3]).min(own[1] + own[3]);
    [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]
}

fn walk_generic_ui_node(
    entity: bevy::ecs::entity::Entity,
    inherited_clip: Option<[f32; 4]>,
    inherited_visible: bool,
    query: &GenericUiQuery,
    images: &Assets<Image>,
    texture_cache: &mut DecodedTextureCache,
    texture_already_uploaded: &impl Fn(AssetId<Image>) -> bool,
    out: &mut Vec<GenericUiNode>,
) {
    let Ok((node, computed, stack_index, transform, children, background, border_color, text, visibility, image)) =
        query.get(entity)
    else {
        return;
    };
    if node.display == Display::None {
        return;
    }
    let visible = match visibility {
        Some(Visibility::Hidden) => false,
        Some(Visibility::Visible) => true,
        _ => inherited_visible,
    };
    let inv_scale = computed.inverse_scale_factor();
    let size = computed.size() * inv_scale;
    let affine = transform.affine();
    let (_, rotation, _) = affine.to_scale_angle_translation();
    let center = affine.translation * inv_scale;

    let background_color = background.map(|bg| {
        let c = bg.0.to_srgba();
        [c.red, c.green, c.blue, c.alpha]
    });
    let border = computed.border;
    let border_width = ((border.min_inset.x + border.min_inset.y + border.max_inset.x + border.max_inset.y) / 4.0) * inv_scale;
    let border_color = border_color.filter(|_| border_width > 0.0).map(|bc| {
        let c = bc.top.to_srgba();
        [c.red, c.green, c.blue, c.alpha]
    });
    let corner_radius = computed.border_radius.top_left * inv_scale;
    let text_snapshot = text.map(|(text, color, font)| {
        let c = color.0.to_srgba();
        GenericUiText { content: text.0.clone(), color: [c.red, c.green, c.blue, c.alpha], font_size: font_size_px(font.font_size) }
    });

    let image_snapshot = image
        .filter(|_| visible)
        .and_then(|image| decode_texture(&image.image, images, texture_cache, texture_already_uploaded));

    if visible
        && (background_color.is_some()
            || border_color.is_some()
            || text_snapshot.is_some()
            || image_snapshot.is_some())
    {
        out.push(GenericUiNode {
            center: center.to_array(),
            size: size.to_array(),
            rotation,
            background_color,
            border_color,
            border_width,
            corner_radius,
            text: text_snapshot,
            image: image_snapshot,
            clip_rect: inherited_clip,
            stack_index: stack_index.0,
        });
    }

    let clips_children = matches!(node.overflow.x, OverflowAxis::Clip | OverflowAxis::Hidden | OverflowAxis::Scroll)
        || matches!(node.overflow.y, OverflowAxis::Clip | OverflowAxis::Hidden | OverflowAxis::Scroll);
    let child_clip = if clips_children {
        let own_rect = [center.x - size.x / 2.0, center.y - size.y / 2.0, size.x, size.y];
        Some(intersect_clip_rect(inherited_clip, own_rect))
    } else {
        inherited_clip
    };

    let Some(children) = children else { return };
    for &child in children.iter() {
        walk_generic_ui_node(child, child_clip, visible, query, images, texture_cache, texture_already_uploaded, out);
    }
}

fn extract_generic_ui_nodes(
    world: &mut bevy::ecs::world::World,
    queries: &mut ExtractQueries,
    texture_already_uploaded: &impl Fn(AssetId<Image>) -> bool,
) -> Vec<GenericUiNode> {
    let roots: Vec<_> = queries
        .ui_roots
        .get(world)
        .expect("system param validation failed")
        .iter()
        .collect();

    let (node_query, images, mut texture_cache) =
        queries.ui_nodes.get_mut(world).expect("system param validation failed");

    let mut out = Vec::new();
    for root in roots {
        walk_generic_ui_node(root, None, true, &node_query, &images, &mut texture_cache, texture_already_uploaded, &mut out);
    }
    out.sort_by_key(|node| node.stack_index);
    out
}
