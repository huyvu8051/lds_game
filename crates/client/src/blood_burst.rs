//! The spray a round makes going in, and the frames it is drawn with.
//!
//! The burst used to be one picture -- `splatter_0.png`, the same dried
//! stain the floor gets -- scaled from 0.35 to 1.7 and faded out over 0.22s.
//! A still image growing and dimming reads as a decal expanding, not as
//! something thrown, which is why it never looked like the shipped games
//! however the numbers were tuned.
//!
//! What they draw is a flipbook: a real sequence, every frame a different
//! shape, played once. This generates that sequence rather than shipping it,
//! which also settles the motion-vector question -- motion vectors exist to
//! interpolate between frames so a sheet can ship fewer of them, and nothing
//! here is shipped. Frames are cheap when they are computed at load, so the
//! answer is simply to compute enough of them.

use bevy::image::Image;
use bevy::math::ops;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Frames in the burst sequence.
///
/// The burst lives `BLOOD_BURST_LIFETIME`, so at sixty frames a second the
/// eye gets about thirteen of these. More than that is paid for and never
/// seen; fewer and the sequence steps visibly.
pub(crate) const BURST_FRAMES: usize = 16;

/// Side of each generated frame, in pixels.
pub(crate) const BURST_FRAME_SIZE: u32 = 96;

/// Blobs thrown by one burst. They are the shape of it: a few large near the
/// middle and a scatter of small ones running ahead, which is what separates
/// a spray from a splash.
const BURST_BLOBS: usize = 26;

/// How far the furthest blob has travelled by the last frame, as a fraction
/// of the frame's half-width. Under 1.0 so the outermost blob still has its
/// falloff inside the texture rather than clipped at the edge.
const BURST_REACH: f32 = 0.86;

/// How far a blob is drawn out behind itself, per unit of speed.
///
/// A droplet moving fast is not a circle: it is a streak pointing back the
/// way it came, and that one fact is most of the difference between a spray
/// and a handful of beads. Asymmetric -- the tail is the stretch, the nose
/// keeps a quarter of it -- because a drop leaves its trail behind, not in
/// front.
const BURST_STRETCH: f32 = 4.2;

/// How sharply the tail narrows to a point.
///
/// An ellipse stretched along its travel is longer but still blunt at both
/// ends, which reads as a grain of rice. A thrown drop is a comet: round at
/// the head, drawn to nothing at the tail. The width is tapered along the
/// axis rather than the length being raised again -- past a point, more
/// length on a blunt shape just makes a longer grain of rice.
const BURST_TAIL_POINT: f32 = 1.8;

/// What fraction of its own travel a blob's tail may fill. Under one, so
/// there is always clear space between the tip of a tail and the centre.
const BURST_TAIL_ROOM: f32 = 0.62;
/// And the nose. Pointed too, so a streak is a spindle rather than a
/// tadpole -- but less sharply than the tail, which is the only thing left
/// saying which way the drop was going.
const BURST_NOSE_POINT: f32 = 1.25;

/// The faint wide half of a streak, against its dense core.
///
/// One falloff gives one flat shape. Two -- a wide soft one at this weight
/// and a narrow hard one at full -- give a drop a thick middle and a thin
/// edge, which is the only depth available when the colour is a constant
/// and the shape lives in the alpha.
const BURST_HALO: f32 = 0.5;
const BURST_HALO_FALLOFF: f32 = 1.4;
const BURST_CORE_FALLOFF: f32 = 5.0;

/// How far the rim wanders from a circle, by the last frame.
///
/// Two octaves around the blob's own angle. Scaled by life so a blob starts
/// whole and comes apart, rather than being ragged from the first frame
/// where nothing has had time to tear yet.
const BURST_TEAR: f32 = 0.45;

/// The mass at the point of impact, as a fraction of the half-width, and how
/// much of the sequence it survives.
///
/// Without it the first frame is already twenty-six separate dots, which
/// reads as a shotgun pattern. Blood leaves a wound as one body and breaks
/// up on the way out.
const BURST_CORE_RADIUS: f32 = 0.30;
const BURST_CORE_LIFE: f32 = 0.45;

/// One deterministic stream, so a given variant is the same every run and a
/// frame can be regenerated without the sequence shifting under it.
fn hash01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 13;
    (x & 0x00FF_FFFF) as f32 / 0x0100_0000 as f32
}

struct Blob {
    /// Direction out from the centre.
    dir: Vec2,
    /// Its own phase for the torn rim, so two blobs never tear alike.
    seed: f32,
    /// How far along `BURST_REACH` this one gets, and how fast it leaves.
    reach: f32,
    speed: f32,
    /// Radius at birth, as a fraction of the half-width.
    radius: f32,
}

fn blobs_for(variant: usize) -> Vec<Blob> {
    (0..BURST_BLOBS)
        .map(|i| {
            let s = (variant * 977 + i * 131) as u32;
            let angle = hash01(s) * std::f32::consts::TAU;
            // Squared, so most blobs stay near the middle and a few run out
            // ahead. An even spread reads as a ring rather than a spray.
            let t = hash01(s + 7);
            Blob {
                dir: Vec2::new(ops::cos(angle), ops::sin(angle)),
                seed: hash01(s + 23) * std::f32::consts::TAU,
                reach: t * t,
                speed: 0.55 + hash01(s + 13) * 0.45,
                radius: 0.07 + (1.0 - t) * 0.17 + hash01(s + 19) * 0.05,
            }
        })
        .collect()
}

/// A wide faint shoulder with a dense middle, from one distance.
///
/// `e` is one at the centre of a shape and zero at its rim.
fn depth(e: f32) -> f32 {
    let halo = e.powf(BURST_HALO_FALLOFF) * BURST_HALO;
    let core = e.powf(BURST_CORE_FALLOFF);
    halo.max(core)
}

/// How far the rim sits from a circle at this angle: two octaves, growing
/// with life. The same idea as the wound shader's torn edge, which moves a
/// boundary in and out rather than fading it, and for the same reason -- a
/// fading disc reads as a disc.
fn tear_at(angle: f32, seed: f32, life: f32) -> f32 {
    let n = ops::sin(angle * 5.0 + seed) * 0.6 + ops::sin(angle * 11.0 + seed * 2.3) * 0.4;
    (1.0 + n * BURST_TEAR * life).max(0.15)
}

/// One frame of the sequence, `step` of `BURST_FRAMES`.
///
/// White with an alpha shape: the material carries the colour, so the blood's
/// own red is one constant rather than four variants of sixteen frames.
fn burst_frame(variant: usize, step: usize, size: u32) -> Image {
    Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        TextureDimension::D2,
        burst_frame_rgba(variant, step, size),
        TextureFormat::Rgba8UnormSrgb,
        // Not RENDER_WORLD: the native extractor reads image.data, and a
        // frame whose CPU copy was dropped draws as an untextured square.
        crate::gltf_usages(),
    )
}

/// The pixels of one frame, with no engine in the way.
///
/// Split out so the sequence can be looked at without starting the game --
/// judging a flipbook by firing a rifle at a wall and squinting is how the
/// old one stayed a growing decal for as long as it did.
pub(crate) fn burst_frame_rgba(variant: usize, step: usize, size: u32) -> Vec<u8> {
    let blobs = blobs_for(variant);
    let life = step as f32 / (BURST_FRAMES - 1).max(1) as f32;
    // Out fast, then coasting: a spray is given all its speed at once and
    // spends the rest of the frames slowing down.
    let eased = 1.0 - (1.0 - life) * (1.0 - life);
    // Thinning rather than fading: each blob shrinks as it goes, so the
    // sequence breaks up into droplets instead of dimming as one sheet.
    let thin = (1.0 - life * 0.75).max(0.05);

    let centre = (size as f32 - 1.0) * 0.5;
    let mut data = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let px = (x as f32 - centre) / centre;
            let py = (y as f32 - centre) / centre;
            let mut alpha: f32 = 0.0;

            // The mass still at the wound. It goes early, so what is left is
            // the spray -- but for the first frames it is what holds the
            // separate blobs together into one torn shape.
            let core = (1.0 - life / BURST_CORE_LIFE).max(0.0);
            if core > 0.0 {
                let angle = py.atan2(px);
                let r = BURST_CORE_RADIUS * core * tear_at(angle, 0.0, life);
                let d = (px * px + py * py).sqrt() / r.max(1e-4);
                if d < 1.0 {
                    alpha = alpha.max(depth(1.0 - d));
                }
            }

            for blob in &blobs {
                let travel = blob.reach * BURST_REACH * eased * blob.speed;
                let at = blob.dir * travel;
                let r = blob.radius * thin;
                if r <= 1e-4 {
                    continue;
                }
                // Into the blob's own frame: along its travel, and across it.
                let rel = Vec2::new(px - at.x, py - at.y);
                let along = rel.dot(blob.dir);
                let across = rel.dot(Vec2::new(-blob.dir.y, blob.dir.x));
                // Capped against how far this blob has actually travelled.
                // Without that the tail is longer than the trip and reaches
                // back to the origin -- twenty-six of them converging on one
                // point is a sparkle, not a spray, and the first frame is
                // the worst of it because nothing has moved yet.
                let room = travel * BURST_TAIL_ROOM / r;
                let stretch = (1.0 + blob.speed * eased * BURST_STRETCH).min(1.0 + room);
                // Behind, mostly. A drop trails its tail, it does not lead
                // with one.
                let axis = if along < 0.0 { stretch } else { 1.0 + (stretch - 1.0) * 0.25 };
                let torn = r * tear_at(across.atan2(along), blob.seed, life);
                // Along the axis, -1 at the tip of the tail and 1 at the nose.
                let u = along / (torn * axis);
                if u.abs() >= 1.0 {
                    continue;
                }
                // And the width at that point. Both ends close, but the tail
                // closes on a higher power, so it comes to a point while the
                // nose stays round.
                let edge = (1.0 - u.abs()).max(0.0);
                let taper = if along < 0.0 {
                    edge.powf(BURST_TAIL_POINT)
                } else {
                    edge.powf(BURST_NOSE_POINT)
                };
                let w = torn * taper;
                if w <= 1e-4 {
                    continue;
                }
                let d = ((across / w).powi(2) + u * u).sqrt();
                if d >= 1.0 {
                    continue;
                }
                alpha = alpha.max(depth(1.0 - d));
            }
            let i = ((y * size + x) * 4) as usize;
            data[i] = 255;
            data[i + 1] = 255;
            data[i + 2] = 255;
            data[i + 3] = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    data
}

/// Every frame of every variant, as materials ready to swap between.
///
/// Indexed `[variant][frame]`. Built once at startup: sixteen frames of
/// 96 square is 590KB a variant, which is less than the single 512 splatter
/// each burst used to borrow.
/// The frames themselves, kept apart from the materials that tint them.
///
/// `burst_frame` is a pure function of (variant, step), so a second material
/// set built the old way produced byte-identical copies of all of them --
/// 2.36MB of duplicate pixels, which is what the mist layer used to cost
/// before anybody noticed. There is one set now and nothing to share with,
/// so this split buys nothing today; it is here so the next tint cannot make
/// that mistake again.
pub(crate) fn build_burst_images(
    images: &mut Assets<Image>,
    variants: usize,
) -> Vec<Vec<Handle<Image>>> {
    (0..variants)
        .map(|variant| {
            (0..BURST_FRAMES)
                .map(|step| images.add(burst_frame(variant, step, BURST_FRAME_SIZE)))
                .collect()
        })
        .collect()
}

/// One material per frame, over frames somebody else owns.
pub(crate) fn build_burst_materials(
    materials: &mut Assets<StandardMaterial>,
    frames: &[Vec<Handle<Image>>],
    tint: Color,
) -> Vec<Vec<Handle<StandardMaterial>>> {
    frames
        .iter()
        .map(|variant| {
            variant
                .iter()
                .map(|frame| {
                    materials.add(StandardMaterial {
                        base_color: tint,
                        base_color_texture: Some(frame.clone()),
                        alpha_mode: AlphaMode::Blend,
                        unlit: true,
                        cull_mode: None,
                        ..default()
                    })
                })
                .collect()
        })
        .collect()
}

/// Which frame a burst is showing at this point in its life.
///
/// Clamped rather than wrapped: the sequence plays once and holds its last
/// frame for whatever is left, which is nothing at these lifetimes but would
/// otherwise restart the spray if a lifetime were ever raised.
pub(crate) fn burst_frame_index(life: f32) -> usize {
    ((life.clamp(0.0, 1.0) * BURST_FRAMES as f32) as usize).min(BURST_FRAMES - 1)
}


/// Writes the whole sequence as one contact sheet, for looking at.
///
///     BURST_SHEET=/tmp/burst.png cargo test -p client burst_sheet -- --nocapture
#[cfg(test)]
mod preview {
    use super::*;

    #[test]
    fn burst_sheet() {
        let Ok(out) = std::env::var("BURST_SHEET") else { return };
        let size = BURST_FRAME_SIZE;
        let cols = BURST_FRAMES as u32;
        let rows = 4u32;
        let mut sheet = vec![0u8; (size * cols * size * rows * 4) as usize];
        for variant in 0..rows as usize {
            for step in 0..BURST_FRAMES {
                let frame = burst_frame_rgba(variant, step, size);
                for y in 0..size {
                    for x in 0..size {
                        let src = ((y * size + x) * 4) as usize;
                        let dx = step as u32 * size + x;
                        let dy = variant as u32 * size + y;
                        let dst = ((dy * size * cols + dx) * 4) as usize;
                        sheet[dst..dst + 4].copy_from_slice(&frame[src..src + 4]);
                    }
                }
            }
        }
        image::save_buffer(&out, &sheet, size * cols, size * rows, image::ColorType::Rgba8)
            .expect("could not write the contact sheet");
        println!("wrote {out}");
    }
}
