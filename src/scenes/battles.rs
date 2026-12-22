use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::traffic::{Lane, PortTraffic};
use crate::scenes::{
    Actor, Beam, BeamStyle, BurstStyle, Scene, TracerStyle, Viewpoint, euler_yxz,
};

#[derive(Clone, Copy)]
struct Ship {
    pos: Vec3,
    size: f32,
    rot: Vec3,
}

impl Ship {
    fn spawn(
        s: &mut Scene,
        mesh: &'static str,
        pos: Vec3,
        size: f32,
        rot: Vec3,
        glow: f32,
    ) -> Self {
        s.add(mesh, pos, size, rot, glow);
        Self { pos, size, rot }
    }

    fn point(&self, local: Vec3) -> Vec3 {
        self.pos + euler_yxz(self.rot).transform_vector3(local * self.size)
    }
}

fn frac(x: f32) -> f32 {
    x - x.floor()
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn aim_rot(dir: Vec3, roll: f32) -> Vec3 {
    let d = dir.normalize_or_zero();
    if d.length_squared() < 1e-6 {
        return Vec3::new(0.0, 0.0, roll);
    }
    Vec3::new(-d.y.clamp(-1.0, 1.0).asin(), d.x.atan2(d.z), roll)
}

#[allow(clippy::too_many_arguments)]
fn add_ship(
    s: &mut Scene,
    mesh: &'static str,
    pos: Vec3,
    size: f32,
    forward: Vec3,
    roll: f32,
    glow: f32,
    throttle: f32,
) {
    let rot = aim_rot(forward, roll);
    let world = Mat4::from_translation(pos) * euler_yxz(rot) * Mat4::from_scale(Vec3::splat(size));
    s.actors.push(Actor {
        mesh,
        skin: None,
        world,
        glow,
        colour: Vec3::ONE,
        casts: size > 1.8,
        surface: None,
        throttle,
        bend: Vec3::ZERO,
    });
}

fn cubic_bezier(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let s = 1.0 - t;
    p0 * (s * s * s)
        + p1 * (3.0 * t * s * s)
        + p2 * (3.0 * t * t * s)
        + p3 * (t * t * t)
}

fn cycle_pulse(t: f32, duty: f32) -> f32 {
    let f = t.fract();
    if f > duty {
        return 0.0;
    }
    let x = f / duty;
    (x * PI).sin().powf(0.55)
}

#[allow(clippy::too_many_arguments)]
fn emit_missile_arc(
    s: &mut Scene,
    start: Vec3,
    end: Vec3,
    arc_lift: Vec3,
    corkscrew_amp: f32,
    corkscrew_turns: f32,
    phase: f32,
    color: Vec3,
    width: f32,
    intensity: f32,
    impact_color: Vec3,
) {
    let t = phase.fract();
    let dir = (end - start).normalize_or_zero();
    let side = Vec3::Y.cross(dir).normalize_or_zero();
    let up = dir.cross(side).normalize_or_zero();

    let c1 = start.lerp(end, 0.30) + arc_lift;
    let c2 = start.lerp(end, 0.68) + arc_lift * 0.72;

    let sample = |k: f32| -> Vec3 {
        let env = (k * PI).sin();
        let angle = k * TAU * corkscrew_turns + phase.floor() * 1.7;
        let spiral = (side * angle.cos() + up * angle.sin()) * (corkscrew_amp * env);
        cubic_bezier(start, c1, c2, end, k) + spiral
    };

    if t < 0.94 {
        let head_t = (t / 0.94).clamp(0.04, 1.0);
        let tail_t = (head_t - 0.13).max(0.0);
        let mid_t = (head_t - 0.24).max(0.0);
        let head = sample(head_t);
        let tail = sample(tail_t);
        let fade = smoothstep(0.0, 0.06, head_t);
        s.tracer(head, tail, color, width, intensity * fade, TracerStyle::Missile);
        if mid_t < tail_t {
            let tail2 = sample(mid_t);
            s.tracer(
                tail,
                tail2,
                color * 0.58,
                width * 0.72,
                intensity * 0.45 * fade,
                TracerStyle::Ballistic,
            );
        }
        if head_t < 0.10 {
            s.burst(
                start,
                2.2,
                color,
                intensity * (1.0 - head_t / 0.10),
                t,
                BurstStyle::MuzzleFlash,
            );
        }
    } else {
        let imp = (t - 0.94) / 0.06;
        let env = (1.0 - imp).clamp(0.0, 1.0);
        s.burst(
            end,
            4.5 + 3.5 * imp,
            impact_color,
            1.65 * env,
            imp,
            BurstStyle::ShieldHit,
        );
        s.burst(
            end,
            3.2 + 2.0 * imp,
            color,
            1.9 * env,
            imp,
            BurstStyle::Explosion,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn fire_beam(
    s: &mut Scene,
    origin: Vec3,
    contact: Vec3,
    color: Vec3,
    strength: f32,
    width: f32,
    pulse_speed: f32,
    phase: f32,
    style: BeamStyle,
    hit_style: BurstStyle,
    hit_radius: f32,
    light_range: f32,
    light_scale: f32,
) {
    if strength <= 0.02 {
        return;
    }
    s.beam(origin, contact, color, strength, width, pulse_speed, phase, style);
    s.burst(
        origin,
        (width * 3.0).clamp(1.2, 6.5),
        color,
        strength * 0.72,
        phase * 1.3,
        BurstStyle::MuzzleFlash,
    );
    if light_range > 0.1 {
        s.burst_with_light(
            contact,
            hit_radius,
            color,
            strength * 0.92,
            phase,
            hit_style,
            light_range,
            light_scale,
        );
    } else {
        s.burst(contact, hit_radius, color, strength * 0.92, phase, hit_style);
    }
}

#[allow(clippy::too_many_arguments)]
fn fire_salvo(
    s: &mut Scene,
    origin: Vec3,
    target: Vec3,
    u: f32,
    count: usize,
    speed: f32,
    seed: f32,
    streak_frac: f32,
    color: Vec3,
    width: f32,
    intensity: f32,
    style: TracerStyle,
    hit_style: BurstStyle,
    hit_radius: f32,
) {
    let delta = target - origin;
    let inv_n = 1.0 / (count.max(1) as f32);
    for k in 0..count {
        let kf = k as f32;
        let p = frac(u * speed + seed + kf * inv_n);
        let head_t = p.min(1.0);
        let tail_t = (p - streak_frac).max(0.0);
        if head_t > tail_t + 0.005 {
            let head = origin + delta * head_t;
            let tail = origin + delta * tail_t;
            s.tracer(head, tail, color, width, intensity, style);
        }
        if p < 0.14 {
            let flash = (1.0 - p / 0.14) * intensity * 0.75;
            s.burst(
                origin,
                (width * 4.2).clamp(1.3, 4.2),
                color,
                flash,
                seed + kf * 0.37,
                BurstStyle::MuzzleFlash,
            );
        }
        if p > 0.85 {
            let hit = ((p - 0.85) / 0.15) * (1.0 - (p - 0.85) / 0.15) * 4.0 * intensity * 0.85;
            s.burst(
                target,
                hit_radius,
                color,
                hit,
                frac(u * speed * 1.4 + seed + kf * 0.29),
                hit_style,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fire_missiles(
    s: &mut Scene,
    origin: Vec3,
    target: Vec3,
    arc: Vec3,
    u: f32,
    count: usize,
    speed: f32,
    seed: f32,
    color: Vec3,
    width: f32,
    intensity: f32,
    hit_radius: f32,
) {
    let inv_n = 1.0 / (count.max(1) as f32);
    let curve = |t: f32, spread: f32| -> Vec3 {
        let base = origin.lerp(target, t);
        let bell = (t * PI).sin();
        base + arc * (bell * spread)
    };
    for k in 0..count {
        let kf = k as f32;
        let p = frac(u * speed + seed + kf * inv_n);
        let spread = 0.72 + 0.45 * ((kf * 2.13 + seed * 5.0).sin());
        let head_t = p.min(1.0);
        let tail_t = (p - 0.11).max(0.0);
        if head_t > tail_t + 0.005 {
            let head = curve(head_t, spread);
            let tail = curve(tail_t, spread);
            s.tracer(head, tail, color, width, intensity, TracerStyle::Missile);
        }
        if p < 0.10 {
            s.burst(
                origin,
                width * 3.6,
                color,
                (1.0 - p / 0.10) * intensity * 0.65,
                seed + kf * 0.21,
                BurstStyle::MuzzleFlash,
            );
        }
        if p > 0.88 {
            let bloom = (1.0 - (p - 0.88) / 0.12) * intensity * 1.05;
            s.burst(
                target,
                hit_radius,
                Vec3::new(1.0, 0.56, 0.22),
                bloom,
                frac(u * 3.0 + seed + kf * 0.17),
                BurstStyle::Explosion,
            );
        }
    }
}

/// 24. Amarr vs Minmatar capital broadside — Avatar & golden armada vs Ragnarok & rust-iron artillery.
pub fn judgment_day(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-38.0, 44.0, 198.0).lerp(Vec3::new(56.0, 22.0, 172.0), u),
            Vec3::new(0.0, 2.0, -6.0).lerp(Vec3::new(4.0, -2.0, -4.0), u),
            40.0,
            -0.14 + 0.24 * u,
        ),
        sun: Vec3::new(-0.58, 0.34, -0.74),
        sunlight: Vec3::new(9.2, 6.1, 3.3),
        sun_glare: 0.78,
        disc: 0.045,
        spectral_type: "amber",
        ambient: Vec3::new(0.16, 0.15, 0.22),
        bounce: Vec3::new(0.18, 0.13, 0.11),
        fill_axis: Vec3::new(0.62, -0.25, 0.74),
        sky: "a05",
        sky_tint: Vec3::new(0.92, 0.72, 0.56),
        sky_yaw: 0.38,
        stars: 1.05,
        exposure: 1.08,
        bloom: 0.172,
        shadow_center: Vec3::new(0.0, 0.0, -6.0),
        shadow_size: 160.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    let gold = Vec3::new(1.0, 0.76, 0.26);
    let amber_art = Vec3::new(1.0, 0.48, 0.16);
    let fire = Vec3::new(1.0, 0.42, 0.12);

    // Amarr fleet (left flank, advancing +Z/+X slightly)
    let avatar = Ship::spawn(
        &mut s,
        "avatar",
        Vec3::new(-64.0 + 7.0 * u, 4.0 + 2.0 * u, -8.0 + 18.0 * u),
        46.0,
        Vec3::new(0.03, 0.28, -0.10),
        4.6,
    );
    let apoc = Ship::spawn(
        &mut s,
        "apocalypse",
        Vec3::new(-44.0 + 10.0 * u, 26.0 - 4.0 * u, 28.0 + 16.0 * u),
        19.0,
        Vec3::new(-0.04, 0.42, -0.14),
        4.4,
    );
    let ab2 = Ship::spawn(
        &mut s,
        "ab2",
        Vec3::new(-52.0 + 11.0 * u, -20.0 + 3.0 * u, -34.0 + 20.0 * u),
        18.0,
        Vec3::new(0.06, 0.56, -0.08),
        4.3,
    );
    let harb = Ship::spawn(
        &mut s,
        "harbinger",
        Vec3::new(-28.0 + 14.0 * u, 11.0 + 4.0 * u, 48.0 + 12.0 * u),
        12.5,
        Vec3::new(-0.02, 0.68, -0.18),
        4.1,
    );
    let pun1 = Ship::spawn(
        &mut s,
        "punisher",
        Vec3::new(-16.0 + 32.0 * u, 19.0 - 11.0 * u, 16.0 + 28.0 * u),
        5.5,
        aim_rot(Vec3::new(32.0, -11.0, 28.0), -0.32),
        4.2,
    );
    let pun2 = Ship::spawn(
        &mut s,
        "punisher",
        Vec3::new(-24.0 + 38.0 * u, -13.0 + 9.0 * u, 36.0 - 18.0 * u),
        5.2,
        aim_rot(Vec3::new(38.0, 9.0, -18.0), 0.28),
        4.0,
    );

    // Minmatar fleet (right flank, advancing on counter-heading)
    let rag = Ship::spawn(
        &mut s,
        "ragnarok",
        Vec3::new(66.0 - 8.0 * u, -4.0 - 2.0 * u, -12.0 + 16.0 * u),
        48.0,
        Vec3::new(-0.03, -0.34, 0.14),
        4.8,
    );
    let nag = Ship::spawn(
        &mut s,
        "naglfar",
        Vec3::new(42.0 - 7.0 * u, 24.0 - 5.0 * u, -32.0 + 14.0 * u),
        26.0,
        Vec3::new(0.05, -0.58, 0.12),
        4.5,
    );
    let temp = Ship::spawn(
        &mut s,
        "tempest",
        Vec3::new(48.0 - 11.0 * u, -18.0 + 5.0 * u, 28.0 + 14.0 * u),
        20.0,
        Vec3::new(-0.05, -0.62, 0.16),
        4.2,
    );
    let cane = Ship::spawn(
        &mut s,
        "hurricane",
        Vec3::new(28.0 - 12.0 * u, 14.0 - 3.0 * u, 42.0 - 8.0 * u),
        13.0,
        Vec3::new(0.04, -0.78, 0.22),
        4.0,
    );
    let rift1 = Ship::spawn(
        &mut s,
        "rifter",
        Vec3::new(22.0 - 38.0 * u, -10.0 + 14.0 * u, 24.0 - 20.0 * u),
        5.6,
        aim_rot(Vec3::new(-38.0, 14.0, -20.0), 0.35),
        4.1,
    );
    let rift2 = Ship::spawn(
        &mut s,
        "rifter",
        Vec3::new(14.0 - 30.0 * u, 22.0 - 8.0 * u, -14.0 + 34.0 * u),
        5.2,
        aim_rot(Vec3::new(-30.0, -8.0, 34.0), -0.30),
        3.9,
    );

    // Amarr golden tachyon / heavy laser broadsides
    let pulse1 = 0.72 + 0.28 * (u * TAU * 3.0).sin().max(-0.2);
    let pulse2 = 0.70 + 0.30 * (u * TAU * 3.0 + 2.1).sin().max(-0.2);
    let pulse3 = 0.65 + 0.35 * (u * TAU * 4.0 + 1.1).cos().max(-0.15);

    fire_beam(
        &mut s,
        avatar.point(Vec3::new(0.32, 0.14, 0.36)),
        rag.point(Vec3::new(-0.28, 0.10, 0.20)),
        gold,
        2.7 * pulse1,
        0.92,
        0.85,
        0.12,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        9.5,
        62.0,
        1.55,
    );
    fire_beam(
        &mut s,
        avatar.point(Vec3::new(0.34, -0.06, -0.05)),
        rag.point(Vec3::new(-0.30, -0.14, -0.18)),
        gold,
        2.5 * pulse2,
        0.84,
        0.92,
        0.47,
        BeamStyle::Laser,
        BurstStyle::Explosion,
        8.0,
        58.0,
        1.45,
    );
    fire_beam(
        &mut s,
        apoc.point(Vec3::new(0.28, 0.16, 0.38)),
        nag.point(Vec3::new(-0.22, 0.18, 0.12)),
        gold,
        2.1 * pulse3,
        0.58,
        0.95,
        0.24,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        6.5,
        46.0,
        1.25,
    );
    fire_beam(
        &mut s,
        ab2.point(Vec3::new(0.26, 0.10, 0.42)),
        temp.point(Vec3::new(-0.24, -0.08, 0.18)),
        gold,
        2.0 * pulse1,
        0.54,
        0.88,
        0.66,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        5.8,
        42.0,
        1.20,
    );
    fire_beam(
        &mut s,
        harb.point(Vec3::new(0.24, 0.14, 0.40)),
        cane.point(Vec3::new(-0.26, 0.08, 0.15)),
        gold,
        1.7 * pulse2,
        0.42,
        1.05,
        0.81,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        4.4,
        0.0,
        0.0,
    );
    fire_beam(
        &mut s,
        pun1.point(Vec3::new(0.18, 0.10, 0.72)),
        rift1.point(Vec3::new(0.0, 0.08, 0.12)),
        gold,
        1.45 * pulse3,
        0.26,
        1.2,
        0.35,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        2.8,
        0.0,
        0.0,
    );
    fire_beam(
        &mut s,
        pun2.point(Vec3::new(0.18, 0.08, 0.72)),
        temp.point(Vec3::new(-0.26, 0.02, 0.45)),
        gold,
        1.35 * pulse1,
        0.26,
        1.15,
        0.74,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        3.2,
        0.0,
        0.0,
    );

    // Minmatar warm orange artillery & autocannon volleys
    fire_salvo(
        &mut s,
        rag.point(Vec3::new(-0.30, 0.18, 0.24)),
        avatar.point(Vec3::new(0.32, 0.08, 0.14)),
        u,
        6,
        2.1,
        0.08,
        0.13,
        amber_art,
        0.78,
        3.1,
        TracerStyle::Ballistic,
        BurstStyle::Explosion,
        8.5,
    );
    fire_salvo(
        &mut s,
        rag.point(Vec3::new(-0.28, -0.14, -0.22)),
        avatar.point(Vec3::new(0.30, -0.12, -0.25)),
        u,
        5,
        1.9,
        0.43,
        0.12,
        amber_art,
        0.72,
        2.9,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        7.8,
    );
    fire_salvo(
        &mut s,
        nag.point(Vec3::new(-0.24, 0.28, 0.18)),
        apoc.point(Vec3::new(0.28, 0.12, 0.16)),
        u,
        5,
        2.4,
        0.22,
        0.14,
        amber_art,
        0.62,
        2.7,
        TracerStyle::Ballistic,
        BurstStyle::Explosion,
        6.2,
    );
    fire_salvo(
        &mut s,
        temp.point(Vec3::new(-0.26, 0.14, 0.34)),
        ab2.point(Vec3::new(0.26, 0.06, 0.10)),
        u,
        6,
        2.7,
        0.61,
        0.11,
        amber_art,
        0.48,
        2.5,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        5.0,
    );
    fire_salvo(
        &mut s,
        cane.point(Vec3::new(-0.24, 0.12, 0.40)),
        harb.point(Vec3::new(0.24, 0.05, 0.20)),
        u,
        6,
        3.2,
        0.37,
        0.09,
        amber_art,
        0.38,
        2.2,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        4.0,
    );
    fire_salvo(
        &mut s,
        rift1.point(Vec3::new(0.0, 0.08, 0.78)),
        pun1.point(Vec3::new(0.0, 0.0, 0.15)),
        u,
        5,
        3.8,
        0.19,
        0.08,
        amber_art,
        0.30,
        2.0,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        2.6,
    );
    fire_salvo(
        &mut s,
        rift2.point(Vec3::new(0.0, 0.06, 0.78)),
        apoc.point(Vec3::new(0.22, 0.18, -0.25)),
        u,
        5,
        3.5,
        0.74,
        0.08,
        amber_art,
        0.30,
        1.9,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        3.4,
    );

    // Extra hull lighting & sustained battle explosions
    let blast1 = 0.65 + 0.55 * (u * TAU * 2.5 + 0.4).sin().abs();
    s.burst_with_light(
        avatar.point(Vec3::new(0.30, 0.04, 0.12)),
        7.5,
        fire,
        2.1 * blast1,
        u * 3.0,
        BurstStyle::Explosion,
        60.0,
        1.4,
    );
    s.light(
        avatar.point(Vec3::new(0.42, 0.18, 0.26)),
        58.0,
        gold * 2.1,
    );
    s.light(
        rag.point(Vec3::new(-0.42, 0.16, 0.14)),
        60.0,
        amber_art * 2.3,
    );
    s.light(
        nag.point(Vec3::new(-0.36, 0.22, 0.12)),
        48.0,
        amber_art * 1.9,
    );
    s.light(
        apoc.point(Vec3::new(0.35, 0.14, 0.25)),
        44.0,
        gold * 1.8,
    );
    s.light(
        temp.point(Vec3::new(-0.32, 0.06, 0.22)),
        42.0,
        amber_art * 1.7,
    );

    s
}

/// 25. B-R5RB Titan Doomsday — Avatar charges bow flare and unleashes a colossal golden Doomsday lance into Leviathan.
pub fn shattered_throne(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-18.0, 56.0, 212.0).lerp(Vec3::new(34.0, 16.0, 178.0), u),
            Vec3::new(-8.0, 2.0, 0.0).lerp(Vec3::new(14.0, 0.0, -4.0), u),
            39.0,
            -0.16 + 0.28 * u,
        ),
        sun: Vec3::new(-0.35, 0.42, -0.84),
        sunlight: Vec3::new(3.8, 3.1, 2.5),
        sun_glare: 0.42,
        disc: 0.018,
        spectral_type: "amber",
        ambient: Vec3::new(0.08, 0.09, 0.14),
        bounce: Vec3::new(0.09, 0.08, 0.11),
        fill_axis: Vec3::new(0.45, -0.35, 0.82),
        sky: "a04",
        sky_tint: Vec3::new(0.48, 0.42, 0.46),
        sky_yaw: 0.52,
        stars: 1.35,
        exposure: 1.06,
        bloom: 0.188,
        shadow_center: Vec3::new(0.0, 0.0, 0.0),
        shadow_size: 165.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    let dd_gold = Vec3::new(1.0, 0.78, 0.28);
    let laser_gold = Vec3::new(1.0, 0.72, 0.24);
    let ice_blue = Vec3::new(0.42, 0.82, 1.0);
    let emerald = Vec3::new(0.28, 1.0, 0.54);
    let blast_orange = Vec3::new(1.0, 0.48, 0.14);

    // Avatar left, bow aimed straight toward Leviathan ~150 units away
    let avatar = Ship::spawn(
        &mut s,
        "avatar",
        Vec3::new(-76.0 + 4.0 * u, 2.0, 4.0 - 2.0 * u),
        46.0,
        Vec3::new(0.02, 1.54, -0.06),
        5.2,
    );
    // Leviathan right, taking the Doomsday broadside/bow
    let levi = Ship::spawn(
        &mut s,
        "leviathan",
        Vec3::new(74.0 - 3.0 * u, -2.0 - 1.5 * u, -2.0 + 3.0 * u),
        48.0,
        Vec3::new(-0.03, -1.72, 0.09 + 0.06 * smoothstep(0.32, 0.95, u)),
        4.6,
    );

    // Amarr escorts
    let rev = Ship::spawn(
        &mut s,
        "revelation",
        Vec3::new(-48.0 + 6.0 * u, 30.0 - 3.0 * u, -38.0 + 8.0 * u),
        24.0,
        Vec3::new(0.08, 1.18, -0.10),
        4.4,
    );
    let ab2 = Ship::spawn(
        &mut s,
        "ab2",
        Vec3::new(-38.0 + 12.0 * u, -22.0 + 4.0 * u, 36.0 - 6.0 * u),
        16.5,
        Vec3::new(-0.06, 1.88, -0.14),
        4.2,
    );

    // Allied / Caldari escorts
    let phx = Ship::spawn(
        &mut s,
        "phoenix",
        Vec3::new(50.0 - 6.0 * u, 28.0 - 2.0 * u, -34.0 + 10.0 * u),
        24.0,
        Vec3::new(0.06, -1.24, 0.12),
        4.4,
    );
    let thanny = Ship::spawn(
        &mut s,
        "thanatos",
        Vec3::new(42.0 - 9.0 * u, -24.0 + 5.0 * u, 32.0 - 8.0 * u),
        25.0,
        Vec3::new(-0.05, -1.86, 0.16),
        4.2,
    );
    let raven = Ship::spawn(
        &mut s,
        "raven",
        Vec3::new(26.0 - 10.0 * u, 16.0 - 4.0 * u, 44.0 - 10.0 * u),
        15.0,
        Vec3::new(-0.04, -2.02, 0.14),
        4.1,
    );

    // Doomsday charge & firing envelope: charges strongly from u=0..0.24, fires full lance through u=0.92, cools slightly at end
    let bow = avatar.point(Vec3::new(0.0, 0.02, 0.94));
    let dd_impact = levi.point(Vec3::new(-0.18, 0.04, 0.24));
    let charge = smoothstep(0.0, 0.26, u);
    let fire_env = smoothstep(0.18, 0.30, u) * (1.0 - 0.28 * smoothstep(0.86, 1.0, u));
    let dd_pulse = 0.88 + 0.18 * (u * TAU * 7.0).sin();

    // Charging CynoFlare at Avatar bow
    s.burst_with_light(
        bow,
        10.0 + 11.0 * charge + 4.5 * fire_env,
        dd_gold,
        (1.6 + 2.8 * charge + 1.2 * fire_env) * dd_pulse,
        u * 4.5,
        BurstStyle::CynoFlare,
        92.0,
        2.1,
    );

    // Colossal Golden Titan Doomsday Lance
    if fire_env > 0.01 {
        let dd_width = 1.6 + 3.4 * fire_env;
        let dd_str = 5.4 * fire_env * dd_pulse;
        s.beam(
            bow,
            dd_impact,
            dd_gold,
            dd_str,
            dd_width,
            1.45,
            0.15,
            BeamStyle::Doomsday,
        );
        // Tighter incandescent inner core beam
        s.beam(
            bow,
            dd_impact,
            Vec3::new(1.0, 0.95, 0.78),
            dd_str * 0.65,
            dd_width * 0.42,
            1.9,
            0.55,
            BeamStyle::Laser,
        );
        // Cataclysmic Doomsday impact explosion + expanding shield shockwave on Leviathan
        s.burst_with_light(
            dd_impact,
            16.5 * fire_env + 3.0,
            blast_orange,
            4.2 * fire_env * dd_pulse,
            u * 5.0,
            BurstStyle::Explosion,
            105.0,
            2.4,
        );
        s.burst(
            dd_impact + Vec3::new(-4.0, 2.0, 3.0),
            19.0 * fire_env,
            ice_blue,
            2.4 * fire_env,
            frac(u * 3.5),
            BurstStyle::ShieldHit,
        );
        // Secondary hull breach flares along Leviathan's armor
        s.burst_with_light(
            levi.point(Vec3::new(-0.22, 0.18, -0.08)),
            8.5 * fire_env,
            blast_orange,
            2.4 * fire_env * (0.7 + 0.3 * (u * 23.0).sin()),
            u * 3.8 + 0.4,
            BurstStyle::Explosion,
            64.0,
            1.5,
        );
        // Mid-beam ambient glow light illuminating escorts
        let mid_beam = bow.lerp(dd_impact, 0.48);
        s.light(mid_beam, 88.0, dd_gold * (3.2 * fire_env));
    }

    // Escort firefights
    let lp1 = 0.75 + 0.25 * (u * TAU * 3.5).sin();
    let lp2 = 0.72 + 0.28 * (u * TAU * 3.5 + 1.8).cos();
    fire_beam(
        &mut s,
        rev.point(Vec3::new(0.22, 0.16, 0.46)),
        phx.point(Vec3::new(-0.20, 0.12, 0.20)),
        laser_gold,
        2.3 * lp1,
        0.72,
        0.92,
        0.22,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        6.8,
        52.0,
        1.35,
    );
    fire_beam(
        &mut s,
        ab2.point(Vec3::new(0.20, 0.14, 0.48)),
        thanny.point(Vec3::new(-0.26, 0.08, 0.18)),
        laser_gold,
        2.0 * lp2,
        0.52,
        0.88,
        0.61,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        5.5,
        46.0,
        1.25,
    );

    // Capital missile & fighter/railgun counter-fire
    fire_missiles(
        &mut s,
        phx.point(Vec3::new(-0.14, 0.24, 0.35)),
        rev.point(Vec3::new(0.20, 0.06, 0.15)),
        Vec3::new(0.0, 14.0, -10.0),
        u,
        5,
        1.5,
        0.11,
        ice_blue,
        0.65,
        2.6,
        6.5,
    );
    fire_missiles(
        &mut s,
        raven.point(Vec3::new(0.0, 0.22, 0.32)),
        avatar.point(Vec3::new(0.28, 0.14, 0.42)),
        Vec3::new(0.0, 11.0, 14.0),
        u,
        5,
        1.75,
        0.48,
        ice_blue,
        0.52,
        2.3,
        5.5,
    );
    fire_salvo(
        &mut s,
        thanny.point(Vec3::new(-0.20, 0.12, 0.45)),
        ab2.point(Vec3::new(0.22, 0.04, 0.12)),
        u,
        6,
        2.6,
        0.33,
        0.10,
        emerald,
        0.52,
        2.5,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        5.0,
    );

    // Subtle rim lights on capital hulls
    s.light(
        avatar.point(Vec3::new(0.32, 0.26, 0.40)),
        58.0,
        dd_gold * 1.9,
    );
    s.light(
        levi.point(Vec3::new(-0.28, 0.22, 0.42)),
        55.0,
        ice_blue * 1.5,
    );
    s.light(
        phx.point(Vec3::new(-0.26, 0.20, 0.26)),
        44.0,
        ice_blue * 1.4,
    );
    s.light(
        thanny.point(Vec3::new(-0.30, 0.14, 0.30)),
        44.0,
        emerald * 1.5,
    );

    s
}

/// 26. Delve Keepstar Siege — Dreadnought pack dropping onto a cynosural beacon at point-blank range against Keepstar + supers.
pub fn dreadbomb(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(72.0, 46.0, 196.0).lerp(Vec3::new(-28.0, 20.0, 178.0), u),
            Vec3::new(-6.0, 2.0, -14.0).lerp(Vec3::new(6.0, -4.0, -4.0), u),
            42.0,
            0.12 - 0.22 * u,
        ),
        sun: Vec3::new(0.62, 0.38, -0.68),
        sunlight: Vec3::new(5.4, 5.1, 6.2),
        sun_glare: 0.56,
        disc: 0.025,
        spectral_type: "white",
        ambient: Vec3::new(0.11, 0.14, 0.22),
        bounce: Vec3::new(0.14, 0.17, 0.26),
        fill_axis: Vec3::new(-0.55, -0.22, 0.80),
        sky: "c09",
        sky_tint: Vec3::new(0.68, 0.76, 0.94),
        sky_yaw: 0.24,
        stars: 1.25,
        exposure: 1.08,
        bloom: 0.184,
        shadow_center: Vec3::new(-10.0, 0.0, -16.0),
        shadow_size: 175.0,
        seconds: u * 41.0,
        ..Default::default()
    };

    let cyno_cyan = Vec3::new(0.24, 0.88, 1.0);
    let gold_laser = Vec3::new(1.0, 0.76, 0.26);
    let orange_art = Vec3::new(1.0, 0.48, 0.14);
    let torp_blue = Vec3::new(0.45, 0.84, 1.0);
    let emerald = Vec3::new(0.24, 1.0, 0.52);

    // Towering Keepstar & defending supercarriers on left-rear
    let keep = Ship::spawn(
        &mut s,
        "keepstar",
        Vec3::new(-84.0, 8.0, -76.0),
        68.0,
        Vec3::new(0.02, 0.72, -0.05),
        4.6,
    );
    let nyx = Ship::spawn(
        &mut s,
        "nyx",
        Vec3::new(-44.0 + 5.0 * u, 16.0 - 2.0 * u, -6.0 + 8.0 * u),
        27.0,
        Vec3::new(0.05, 1.12, -0.10),
        4.2,
    );
    let aeon = Ship::spawn(
        &mut s,
        "aeon",
        Vec3::new(-40.0 + 4.0 * u, -20.0 + 3.0 * u, 16.0 - 5.0 * u),
        26.0,
        Vec3::new(-0.04, 1.28, 0.08),
        4.4,
    );

    // Cyno beacon drop point right in the attack pocket
    let cyno_pos = Vec3::new(44.0, 4.0, 12.0);
    let cyno_pulse = 0.85 + 0.22 * (u * TAU * 4.0).sin();
    s.burst_with_light(
        cyno_pos,
        18.0,
        cyno_cyan,
        3.4 * cyno_pulse,
        u * 3.2,
        BurstStyle::CynoFlare,
        98.0,
        2.1,
    );
    s.beam(
        cyno_pos + Vec3::new(0.0, -88.0, 0.0),
        cyno_pos + Vec3::new(0.0, 92.0, 0.0),
        cyno_cyan,
        2.6 * cyno_pulse,
        2.1,
        0.72,
        0.25,
        BeamStyle::WarpPillar,
    );

    // Dreadnought drop pack emerging & locking Siege around the cyno
    let drop_ease = smoothstep(0.0, 0.35, u);
    let rev1 = Ship::spawn(
        &mut s,
        "revelation",
        Vec3::new(30.0 - 6.0 * drop_ease, 26.0 - 3.0 * u, 18.0 - 4.0 * u),
        21.0,
        aim_rot(nyx.pos - Vec3::new(30.0, 26.0, 18.0), -0.10),
        4.6,
    );
    let rev2 = Ship::spawn(
        &mut s,
        "revelation",
        Vec3::new(56.0 - 10.0 * drop_ease, -22.0 + 4.0 * u, 28.0 - 6.0 * u),
        20.0,
        aim_rot(aeon.pos - Vec3::new(56.0, -22.0, 28.0), 0.12),
        4.5,
    );
    let nag1 = Ship::spawn(
        &mut s,
        "naglfar",
        Vec3::new(26.0 - 5.0 * drop_ease, -18.0 + 2.0 * u, -24.0 + 6.0 * u),
        23.0,
        aim_rot(aeon.pos - Vec3::new(26.0, -18.0, -24.0), 0.08),
        4.6,
    );
    let nag2 = Ship::spawn(
        &mut s,
        "naglfar",
        Vec3::new(62.0 - 8.0 * drop_ease, 18.0 - 2.0 * u, -16.0 + 5.0 * u),
        21.0,
        aim_rot(keep.pos - Vec3::new(62.0, 18.0, -16.0), -0.14),
        4.4,
    );
    let phx = Ship::spawn(
        &mut s,
        "phoenix",
        Vec3::new(52.0 - 7.0 * drop_ease, 2.0 + 3.0 * u, 42.0 - 8.0 * u),
        22.0,
        aim_rot(nyx.pos - Vec3::new(52.0, 2.0, 42.0), 0.15),
        4.5,
    );
    let moros = Ship::spawn(
        &mut s,
        "moros",
        Vec3::new(18.0 - 4.0 * drop_ease, 4.0 - 2.0 * u, 22.0 - 4.0 * u),
        21.0,
        aim_rot(nyx.pos - Vec3::new(18.0, 4.0, 22.0), -0.12),
        4.6,
    );

    // Revelations firing Siege Tachyon/Pulse lasers
    let p1 = 0.72 + 0.28 * (u * TAU * 3.0).sin();
    let p2 = 0.70 + 0.30 * (u * TAU * 3.0 + 2.2).cos();
    fire_beam(
        &mut s,
        rev1.point(Vec3::new(0.18, 0.14, 0.62)),
        nyx.point(Vec3::new(0.24, 0.14, 0.15)),
        gold_laser,
        2.5 * p1,
        0.74,
        0.92,
        0.18,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        7.8,
        56.0,
        1.5,
    );
    fire_beam(
        &mut s,
        rev2.point(Vec3::new(0.16, 0.12, 0.62)),
        aeon.point(Vec3::new(0.26, -0.08, 0.22)),
        gold_laser,
        2.4 * p2,
        0.72,
        0.88,
        0.54,
        BeamStyle::Laser,
        BurstStyle::Explosion,
        7.2,
        54.0,
        1.45,
    );

    // Defending Aeon & Keepstar point-defense laser fire back into the dread pack
    fire_beam(
        &mut s,
        aeon.point(Vec3::new(0.28, 0.14, 0.35)),
        nag1.point(Vec3::new(-0.18, 0.10, 0.24)),
        gold_laser,
        2.1 * p1,
        0.62,
        0.96,
        0.76,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        6.5,
        48.0,
        1.3,
    );
    fire_beam(
        &mut s,
        keep.point(Vec3::new(0.36, 0.12, 0.44)),
        nag2.point(Vec3::new(0.14, 0.16, 0.28)),
        cyno_cyan,
        2.3 * p2,
        0.85,
        1.1,
        0.33,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        7.5,
        52.0,
        1.35,
    );

    // Naglfars pounding autocannon/artillery shells
    fire_salvo(
        &mut s,
        nag1.point(Vec3::new(0.16, 0.24, 0.56)),
        aeon.point(Vec3::new(0.22, 0.10, -0.14)),
        u,
        6,
        2.3,
        0.14,
        0.13,
        orange_art,
        0.72,
        2.9,
        TracerStyle::Ballistic,
        BurstStyle::Explosion,
        7.0,
    );
    fire_salvo(
        &mut s,
        nag2.point(Vec3::new(0.14, 0.22, 0.54)),
        keep.point(Vec3::new(0.30, 0.06, 0.32)),
        u,
        5,
        1.9,
        0.51,
        0.12,
        orange_art,
        0.68,
        2.7,
        TracerStyle::Ballistic,
        BurstStyle::Explosion,
        8.5,
    );

    // Phoenix launching curved capital Citadel Torpedo volleys
    fire_missiles(
        &mut s,
        phx.point(Vec3::new(0.0, 0.26, 0.46)),
        nyx.point(Vec3::new(0.18, 0.10, -0.18)),
        Vec3::new(0.0, 18.0, 14.0),
        u,
        6,
        1.45,
        0.22,
        torp_blue,
        0.74,
        2.9,
        8.0,
    );
    fire_missiles(
        &mut s,
        phx.point(Vec3::new(-0.18, -0.14, 0.48)),
        aeon.point(Vec3::new(0.20, 0.04, 0.16)),
        Vec3::new(4.0, -14.0, 16.0),
        u,
        5,
        1.65,
        0.67,
        torp_blue,
        0.66,
        2.6,
        7.2,
    );

    // Moros unleashing point-blank emerald plasma blaster bursts & Nyx counter-blasters
    fire_salvo(
        &mut s,
        moros.point(Vec3::new(0.16, 0.12, 0.62)),
        nyx.point(Vec3::new(0.26, -0.06, 0.22)),
        u,
        7,
        3.2,
        0.29,
        0.10,
        emerald,
        0.68,
        3.1,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        6.8,
    );
    fire_salvo(
        &mut s,
        nyx.point(Vec3::new(0.28, -0.08, 0.36)),
        moros.point(Vec3::new(-0.16, 0.10, 0.22)),
        u,
        6,
        2.9,
        0.73,
        0.10,
        emerald,
        0.54,
        2.5,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        5.8,
    );

    // Hull illumination lights
    s.light(nyx.point(Vec3::new(0.32, 0.18, 0.16)), 58.0, emerald * 2.1);
    s.light(aeon.point(Vec3::new(0.36, 0.12, 0.18)), 56.0, orange_art * 2.1);
    s.light(moros.point(Vec3::new(0.20, 0.18, 0.56)), 46.0, emerald * 1.9);
    s.light(rev1.point(Vec3::new(0.24, 0.22, 0.54)), 44.0, gold_laser * 1.8);
    s.light(keep.point(Vec3::new(0.42, 0.16, 0.40)), 72.0, cyno_cyan * 1.9);

    s
}

/// 27. Black Rise Caldari vs Gallente — Ice-blue railgun slugs & missiles vs surging emerald blaster bursts.
pub fn railgun_alley(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-32.0, 38.0, 178.0).lerp(Vec3::new(42.0, 14.0, 158.0), u),
            Vec3::new(0.0, 1.0, -4.0).lerp(Vec3::new(-2.0, -2.0, 4.0), u),
            40.0,
            0.14 - 0.25 * u,
        ),
        sun: Vec3::new(-0.68, 0.36, 0.64),
        sunlight: Vec3::new(4.8, 6.4, 8.9),
        sun_glare: 0.55,
        disc: 0.022,
        spectral_type: "blue",
        ambient: Vec3::new(0.11, 0.17, 0.26),
        bounce: Vec3::new(0.12, 0.22, 0.34),
        fill_axis: Vec3::new(0.58, -0.24, -0.78),
        sky: "c06",
        sky_tint: Vec3::new(0.72, 0.86, 1.08),
        sky_yaw: 0.31,
        stars: 1.28,
        exposure: 1.07,
        bloom: 0.168,
        shadow_center: Vec3::ZERO,
        shadow_size: 145.0,
        seconds: u * 41.0,
        ..Default::default()
    };

    let rail_ice = Vec3::new(0.42, 0.84, 1.0);
    let missile_cyan = Vec3::new(0.58, 0.90, 1.0);
    let blaster_em = Vec3::new(0.22, 1.0, 0.48);

    // Caldari firing line (left side, crisp echelon formation)
    let chimera = Ship::spawn(
        &mut s,
        "chimera",
        Vec3::new(-64.0 + 4.0 * u, 6.0, -18.0 + 8.0 * u),
        32.0,
        Vec3::new(0.03, 1.34, -0.06),
        4.4,
    );
    let rokh1 = Ship::spawn(
        &mut s,
        "rokh",
        Vec3::new(-40.0 + 7.0 * u, 20.0 - 2.0 * u, 16.0 + 6.0 * u),
        20.0,
        Vec3::new(-0.04, 1.48, -0.10),
        4.5,
    );
    let rokh2 = Ship::spawn(
        &mut s,
        "rokh",
        Vec3::new(-44.0 + 6.0 * u, -16.0 + 3.0 * u, 8.0 + 10.0 * u),
        19.0,
        Vec3::new(0.05, 1.42, -0.08),
        4.4,
    );
    let raven = Ship::spawn(
        &mut s,
        "raven",
        Vec3::new(-54.0 + 8.0 * u, -2.0 + 4.0 * u, 38.0 - 4.0 * u),
        19.5,
        Vec3::new(0.02, 1.72, -0.12),
        4.3,
    );
    let moa = Ship::spawn(
        &mut s,
        "moa",
        Vec3::new(-24.0 + 12.0 * u, 10.0 + 5.0 * u, 36.0 - 8.0 * u),
        11.0,
        Vec3::new(-0.06, 1.66, -0.18),
        4.2,
    );
    let merlin1 = Ship::spawn(
        &mut s,
        "merlin",
        Vec3::new(-18.0 + 30.0 * u, 24.0 - 14.0 * u, 24.0 - 16.0 * u),
        5.4,
        aim_rot(Vec3::new(30.0, -14.0, -16.0), -0.34),
        4.2,
    );
    let merlin2 = Ship::spawn(
        &mut s,
        "merlin",
        Vec3::new(-22.0 + 34.0 * u, -18.0 + 12.0 * u, 32.0 - 22.0 * u),
        5.0,
        aim_rot(Vec3::new(34.0, 12.0, -22.0), 0.30),
        4.0,
    );

    // Gallente surging brawl fleet (right side, diving aggressively inward)
    let thanny = Ship::spawn(
        &mut s,
        "thanatos",
        Vec3::new(62.0 - 9.0 * u, -4.0 + 2.0 * u, -14.0 + 6.0 * u),
        33.0,
        Vec3::new(-0.02, -1.44, 0.08),
        4.3,
    );
    let mega1 = Ship::spawn(
        &mut s,
        "megathron",
        Vec3::new(38.0 - 16.0 * u, 16.0 - 5.0 * u, 10.0 + 4.0 * u),
        21.0,
        Vec3::new(0.04, -1.58, 0.16),
        4.5,
    );
    let mega2 = Ship::spawn(
        &mut s,
        "megathron",
        Vec3::new(42.0 - 15.0 * u, -18.0 + 4.0 * u, -8.0 + 12.0 * u),
        19.5,
        Vec3::new(-0.05, -1.36, 0.14),
        4.4,
    );
    let hyperion = Ship::spawn(
        &mut s,
        "hyperion",
        Vec3::new(26.0 - 14.0 * u, 2.0 - 3.0 * u, 32.0 - 10.0 * u),
        20.5,
        Vec3::new(0.03, -1.82, 0.18),
        4.6,
    );
    let brutix = Ship::spawn(
        &mut s,
        "brutix",
        Vec3::new(22.0 - 18.0 * u, -12.0 + 8.0 * u, 26.0 - 6.0 * u),
        12.5,
        Vec3::new(-0.06, -1.64, 0.22),
        4.3,
    );
    let inc1 = Ship::spawn(
        &mut s,
        "incursus",
        Vec3::new(16.0 - 32.0 * u, 18.0 - 10.0 * u, -12.0 + 28.0 * u),
        5.5,
        aim_rot(Vec3::new(-32.0, -10.0, 28.0), 0.36),
        4.2,
    );
    let inc2 = Ship::spawn(
        &mut s,
        "incursus",
        Vec3::new(12.0 - 28.0 * u, -20.0 + 14.0 * u, 18.0 - 24.0 * u),
        5.2,
        aim_rot(Vec3::new(-28.0, 14.0, -24.0), -0.32),
        4.0,
    );

    // Caldari ice-blue railgun slugs (crisp long streaks!)
    fire_salvo(
        &mut s,
        rokh1.point(Vec3::new(0.16, 0.18, 0.60)),
        mega1.point(Vec3::new(-0.18, 0.08, 0.20)),
        u,
        7,
        3.4,
        0.05,
        0.18,
        rail_ice,
        0.58,
        3.3,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        6.5,
    );
    fire_salvo(
        &mut s,
        rokh1.point(Vec3::new(-0.14, 0.16, 0.48)),
        hyperion.point(Vec3::new(0.14, 0.12, 0.22)),
        u,
        6,
        3.1,
        0.41,
        0.17,
        rail_ice,
        0.52,
        3.0,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        6.0,
    );
    fire_salvo(
        &mut s,
        rokh2.point(Vec3::new(0.16, 0.14, 0.58)),
        mega2.point(Vec3::new(-0.16, 0.06, 0.25)),
        u,
        7,
        3.3,
        0.23,
        0.18,
        rail_ice,
        0.56,
        3.2,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        6.2,
    );
    fire_salvo(
        &mut s,
        moa.point(Vec3::new(0.12, 0.14, 0.62)),
        brutix.point(Vec3::new(0.10, 0.08, 0.24)),
        u,
        6,
        3.8,
        0.64,
        0.15,
        rail_ice,
        0.40,
        2.6,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        4.4,
    );
    fire_salvo(
        &mut s,
        merlin1.point(Vec3::new(0.0, 0.08, 0.78)),
        inc1.point(Vec3::new(0.0, 0.04, 0.12)),
        u,
        5,
        4.2,
        0.18,
        0.12,
        rail_ice,
        0.30,
        2.3,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        2.8,
    );

    // Raven & Chimera curving cruise missile salvos
    fire_missiles(
        &mut s,
        raven.point(Vec3::new(0.0, 0.22, 0.42)),
        hyperion.point(Vec3::new(-0.10, 0.10, 0.14)),
        Vec3::new(0.0, 14.0, 14.0),
        u,
        6,
        1.75,
        0.12,
        missile_cyan,
        0.56,
        2.6,
        6.2,
    );
    fire_missiles(
        &mut s,
        chimera.point(Vec3::new(0.14, 0.22, 0.48)),
        thanny.point(Vec3::new(-0.16, 0.12, 0.16)),
        Vec3::new(0.0, 18.0, -12.0),
        u,
        5,
        1.45,
        0.55,
        missile_cyan,
        0.64,
        2.8,
        7.4,
    );

    // Gallente emerald-green plasma blaster volleys (chunky, high-ROF!)
    fire_salvo(
        &mut s,
        hyperion.point(Vec3::new(0.16, 0.12, 0.64)),
        rokh1.point(Vec3::new(0.18, -0.06, 0.24)),
        u,
        8,
        3.6,
        0.09,
        0.09,
        blaster_em,
        0.66,
        3.2,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        6.4,
    );
    fire_salvo(
        &mut s,
        mega1.point(Vec3::new(0.14, 0.14, 0.64)),
        chimera.point(Vec3::new(0.24, 0.08, 0.28)),
        u,
        7,
        3.2,
        0.37,
        0.09,
        blaster_em,
        0.64,
        3.1,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        7.0,
    );
    fire_salvo(
        &mut s,
        mega2.point(Vec3::new(0.14, 0.10, 0.62)),
        rokh2.point(Vec3::new(0.18, 0.08, 0.18)),
        u,
        7,
        3.4,
        0.68,
        0.09,
        blaster_em,
        0.62,
        3.0,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        6.0,
    );
    fire_salvo(
        &mut s,
        brutix.point(Vec3::new(0.12, 0.10, 0.64)),
        raven.point(Vec3::new(0.16, 0.04, 0.26)),
        u,
        7,
        4.0,
        0.27,
        0.08,
        blaster_em,
        0.48,
        2.7,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        4.8,
    );
    fire_salvo(
        &mut s,
        thanny.point(Vec3::new(0.20, 0.14, 0.50)),
        chimera.point(Vec3::new(0.26, -0.10, -0.10)),
        u,
        6,
        2.5,
        0.52,
        0.10,
        blaster_em,
        0.68,
        2.9,
        TracerStyle::Plasma,
        BurstStyle::Explosion,
        7.2,
    );
    fire_salvo(
        &mut s,
        inc2.point(Vec3::new(0.0, 0.06, 0.78)),
        merlin2.point(Vec3::new(0.0, 0.04, 0.10)),
        u,
        6,
        4.4,
        0.44,
        0.07,
        blaster_em,
        0.34,
        2.3,
        TracerStyle::Plasma,
        BurstStyle::ShieldHit,
        2.8,
    );

    // Dynamic cyan & emerald hull lights
    s.light(rokh1.point(Vec3::new(0.26, 0.22, 0.56)), 52.0, rail_ice * 2.4);
    s.light(rokh2.point(Vec3::new(0.26, 0.18, 0.52)), 48.0, rail_ice * 2.1);
    s.light(chimera.point(Vec3::new(0.32, 0.14, 0.28)), 58.0, blaster_em * 2.0);
    s.light(raven.point(Vec3::new(0.24, 0.20, 0.36)), 46.0, rail_ice * 1.9);
    s.light(hyperion.point(Vec3::new(0.24, 0.18, 0.58)), 52.0, blaster_em * 2.4);
    s.light(mega1.point(Vec3::new(0.24, 0.16, 0.54)), 50.0, blaster_em * 2.2);
    s.light(mega2.point(Vec3::new(-0.22, 0.16, 0.32)), 48.0, rail_ice * 2.0);
    s.light(thanny.point(Vec3::new(-0.28, 0.18, 0.34)), 56.0, rail_ice * 1.9);

    s
}

/// 28. Pochven Triglavian Ambush — Orbiting Triglavian pack spooling crimson Disintegrators onto cornered Rokh + Raven.
pub fn triangle_of_fire(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-54.0, 48.0, 156.0).lerp(Vec3::new(62.0, 18.0, 148.0), u),
            Vec3::new(-2.0, 0.0, 0.0).lerp(Vec3::new(4.0, -2.0, 2.0), u),
            41.0,
            -0.12 + 0.24 * u,
        ),
        sun: Vec3::new(0.26, 0.12, -0.96),
        sunlight: Vec3::new(11.4, 2.35, 0.88),
        sun_glare: 0.86,
        disc: 0.142,
        spectral_type: "ember",
        ambient: Vec3::new(0.16, 0.09, 0.11),
        bounce: Vec3::new(0.22, 0.08, 0.07),
        fill_axis: Vec3::new(-0.42, 0.36, 0.83),
        sky: "m06",
        sky_tint: Vec3::new(1.06, 0.42, 0.32),
        sky_lift: Vec3::new(0.011, 0.002, 0.002),
        sky_yaw: 0.28,
        stars: 0.86,
        exposure: 1.08,
        bloom: 0.182,
        shadow_center: Vec3::ZERO,
        shadow_size: 135.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    let trig_red = Vec3::new(1.25, 0.24, 0.08);
    let trig_hot = Vec3::new(1.35, 0.42, 0.12);
    let ice_blue = Vec3::new(0.42, 0.84, 1.0);

    // Cornered Caldari battleship pair near center
    let rokh = Ship::spawn(
        &mut s,
        "rokh",
        Vec3::new(-14.0 + 3.0 * u, 6.0 - 2.0 * u, 4.0 + 4.0 * u),
        22.0,
        Vec3::new(0.04, 0.45 + 0.18 * u, -0.09),
        4.2,
    );
    let raven = Ship::spawn(
        &mut s,
        "raven",
        Vec3::new(16.0 - 4.0 * u, -7.0 + 2.0 * u, -8.0 + 5.0 * u),
        21.0,
        Vec3::new(-0.05, -2.35 + 0.22 * u, 0.11),
        4.1,
    );

    // Orbiting Triglavian hunting pack (spiraling smoothly around the Caldari pair)
    let orb = |radius: f32, angle0: f32, speed: f32, y_base: f32, y_amp: f32| -> (Vec3, Vec3) {
        let a = angle0 + u * speed;
        let pos = Vec3::new(a.cos() * radius, y_base + (a * 1.3).sin() * y_amp, a.sin() * radius);
        let vel = Vec3::new(-a.sin() * radius * speed, (a * 1.3).cos() * y_amp * 1.3 * speed, a.cos() * radius * speed);
        (pos, vel)
    };

    let (vp, vv) = orb(64.0, 2.35, 0.72, 16.0, 9.0);
    let vigil = Ship::spawn(&mut s, "vigil", vp, 26.0, aim_rot(vv, -0.26), 5.6);

    let (dp, dv) = orb(56.0, 0.45, 0.88, -14.0, 11.0);
    let drek = Ship::spawn(&mut s, "drekavac", dp, 16.5, aim_rot(dv, 0.28), 5.4);

    let (tp, tv) = orb(50.0, 4.15, 1.02, 18.0, 8.0);
    let tgc = Ship::spawn(&mut s, "tgc", tp, 13.0, aim_rot(tv, -0.32), 5.3);

    let (kp, kv) = orb(42.0, 5.45, 1.24, -18.0, 10.0);
    let kiki = Ship::spawn(&mut s, "kikimora", kp, 9.2, aim_rot(kv, 0.36), 5.2);

    let (d1p, d1v) = orb(36.0, 1.45, 1.48, 22.0, 7.0);
    let dam1 = Ship::spawn(&mut s, "damavik", d1p, 6.4, aim_rot(d1v, -0.40), 5.1);

    let (d2p, d2v) = orb(38.0, 3.25, 1.42, -10.0, 9.0);
    let dam2 = Ship::spawn(&mut s, "damavik", d2p, 6.2, aim_rot(d2v, 0.38), 5.0);

    // Authentic Triglavian Entropic Disintegrator spool-up: visibly ramps in width & intensity with u!
    let spool = smoothstep(0.02, 0.94, u);
    let ramp_w = 0.48 + 1.05 * spool;
    let ramp_i = 0.58 + 1.12 * spool;

    fire_beam(
        &mut s,
        vigil.point(Vec3::new(0.0, 0.05, 0.72)),
        rokh.point(Vec3::new(-0.18, 0.14, 0.22)),
        trig_hot,
        2.4 * ramp_i,
        1.02 * ramp_w,
        1.15,
        0.10,
        BeamStyle::Disintegrator,
        BurstStyle::Explosion,
        5.5 + 4.5 * spool,
        62.0,
        1.65,
    );
    fire_beam(
        &mut s,
        drek.point(Vec3::new(0.0, 0.06, 0.74)),
        raven.point(Vec3::new(0.20, -0.06, 0.20)),
        trig_red,
        2.1 * ramp_i,
        0.78 * ramp_w,
        1.22,
        0.34,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        4.8 + 3.6 * spool,
        54.0,
        1.5,
    );
    fire_beam(
        &mut s,
        tgc.point(Vec3::new(0.0, 0.05, 0.76)),
        rokh.point(Vec3::new(0.20, -0.08, -0.18)),
        trig_red,
        1.9 * ramp_i,
        0.64 * ramp_w,
        1.30,
        0.58,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        4.2 + 3.0 * spool,
        48.0,
        1.4,
    );
    fire_beam(
        &mut s,
        kiki.point(Vec3::new(0.0, 0.04, 0.78)),
        raven.point(Vec3::new(-0.16, 0.12, -0.15)),
        trig_hot,
        1.75 * ramp_i,
        0.52 * ramp_w,
        1.38,
        0.79,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        3.6 + 2.4 * spool,
        42.0,
        1.25,
    );
    fire_beam(
        &mut s,
        dam1.point(Vec3::new(0.0, 0.04, 0.80)),
        rokh.point(Vec3::new(0.06, 0.20, 0.34)),
        trig_red,
        1.5 * ramp_i,
        0.38 * ramp_w,
        1.45,
        0.22,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        3.0 + 1.8 * spool,
        0.0,
        0.0,
    );
    fire_beam(
        &mut s,
        dam2.point(Vec3::new(0.0, 0.04, 0.80)),
        raven.point(Vec3::new(-0.18, -0.10, 0.28)),
        trig_red,
        1.45 * ramp_i,
        0.36 * ramp_w,
        1.50,
        0.67,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        3.0 + 1.8 * spool,
        0.0,
        0.0,
    );

    // Desperate Caldari counter-fire (missiles + railguns)
    fire_missiles(
        &mut s,
        raven.point(Vec3::new(0.0, 0.22, 0.36)),
        drek.pos,
        Vec3::new(0.0, 13.0, 10.0),
        u,
        5,
        1.85,
        0.16,
        ice_blue,
        0.52,
        2.5,
        5.5,
    );
    fire_missiles(
        &mut s,
        raven.point(Vec3::new(-0.16, 0.14, 0.28)),
        vigil.pos,
        Vec3::new(-10.0, 15.0, -8.0),
        u,
        5,
        1.65,
        0.59,
        ice_blue,
        0.54,
        2.6,
        6.2,
    );
    fire_salvo(
        &mut s,
        rokh.point(Vec3::new(0.14, 0.16, 0.56)),
        vigil.point(Vec3::new(0.0, 0.08, 0.15)),
        u,
        6,
        3.2,
        0.24,
        0.16,
        ice_blue,
        0.52,
        2.9,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        5.6,
    );
    fire_salvo(
        &mut s,
        rokh.point(Vec3::new(-0.14, 0.14, 0.44)),
        tgc.pos,
        u,
        5,
        3.6,
        0.71,
        0.14,
        ice_blue,
        0.44,
        2.6,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        4.2,
    );

    // Singularity core glow lights on Triglavian hulls & Caldari shields
    s.light(vigil.point(Vec3::new(0.0, 0.12, 0.52)), 54.0, trig_hot * (2.2 * ramp_i));
    s.light(drek.point(Vec3::new(0.0, 0.10, 0.52)), 44.0, trig_red * (1.8 * ramp_i));
    s.light(rokh.point(Vec3::new(0.0, 0.18, 0.34)), 52.0, ice_blue * 1.9);
    s.light(raven.point(Vec3::new(0.0, 0.16, 0.30)), 48.0, ice_blue * 1.7);

    s
}

/// 29. Fountain Supercarrier Clash — Nyx vs Hel passing on opposite vectors while 18+ fighter craft weave dogfights over a terra limb.
pub fn swarming_skies(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-48.0, 52.0, 192.0).lerp(Vec3::new(58.0, 26.0, 174.0), u),
            Vec3::new(0.0, -4.0, 0.0).lerp(Vec3::new(2.0, -8.0, -6.0), u),
            43.0,
            0.13 - 0.24 * u,
        ),
        sun: Vec3::new(0.56, 0.44, -0.70),
        sunlight: Vec3::new(6.8, 7.2, 6.4),
        sun_glare: 0.62,
        disc: 0.028,
        spectral_type: "amber",
        ambient: Vec3::new(0.13, 0.20, 0.26),
        bounce: Vec3::new(0.11, 0.24, 0.32),
        fill_axis: Vec3::new(-0.48, -0.32, 0.82),
        sky: "g03",
        sky_tint: Vec3::new(0.76, 0.88, 0.92),
        sky_yaw: 0.34,
        stars: 0.96,
        exposure: 1.07,
        bloom: 0.166,
        shadow_center: Vec3::ZERO,
        shadow_size: 165.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    // Lush terrestrial planet limb sweeping across the lower backdrop
    s.planet(
        "terra",
        Vec3::new(-1850.0, -2880.0, -3420.0),
        2520.0,
        Vec3::new(0.12, 1.48 + 0.052 * u, -0.36),
        Some(Vec3::new(0.05, 0.34, 0.56)),
        Some(Vec3::new(0.82, 0.96, 1.02)),
        0.92,
    );

    let emerald = Vec3::new(0.24, 1.0, 0.52);
    let amber_flak = Vec3::new(1.0, 0.54, 0.16);
    let ice_cyan = Vec3::new(0.46, 0.88, 1.0);

    // Nyx and Hel gliding past each other on opposite broadside vectors
    let nyx = Ship::spawn(
        &mut s,
        "nyx",
        Vec3::new(-58.0 + 36.0 * u, 20.0 - 4.0 * u, 24.0 - 16.0 * u),
        42.0,
        Vec3::new(0.04, 1.18, -0.14),
        4.4,
    );
    let hel = Ship::spawn(
        &mut s,
        "hel",
        Vec3::new(60.0 - 38.0 * u, -14.0 + 5.0 * u, -20.0 + 18.0 * u),
        44.0,
        Vec3::new(-0.04, -1.96, 0.16),
        4.5,
    );

    // 24+ fighter-scale craft weaving sweeping dogfight ribbons via PortTraffic battle lanes
    let clock = u * 44.0;
    let lane_a = Lane::new(
        Vec3::new(-145.0, 38.0, 74.0),
        Vec3::new(-38.0, 26.0, 22.0),
        Vec3::new(42.0, -24.0, -14.0),
        Vec3::new(152.0, -10.0, -68.0),
    );
    let lane_b = Lane::new(
        Vec3::new(148.0, 32.0, 62.0),
        Vec3::new(34.0, -18.0, 18.0),
        Vec3::new(-44.0, 24.0, -18.0),
        Vec3::new(-150.0, -16.0, -72.0),
    );
    let lane_c = Lane::new(
        Vec3::new(-128.0, -28.0, -82.0),
        Vec3::new(-22.0, 8.0, -24.0),
        Vec3::new(28.0, 22.0, 28.0),
        Vec3::new(136.0, 44.0, 86.0),
    );

    {
        let mut dogfight = PortTraffic::new(&mut s, Mat4::IDENTITY, clock);
        // 2 convoy lanes (6 + 6 escorts = 12 each -> 24 craft) + 1 skirmish lane (5 craft) + 2 patrols (6 craft) = 35 craft!
        dogfight.line(lane_a, false, 36.0, 4.0, 6, false, true, true);
        dogfight.line(lane_b, false, 39.0, 15.0, 6, false, true, true);
        dogfight.line(lane_c, true, 34.0, 9.0, 5, false, false, true);
        dogfight.patrol(
            Vec3::new(-140.0, 14.0, 48.0),
            Vec3::new(140.0, -8.0, -34.0),
            Vec3::new(0.0, 26.0, 18.0),
            38.0,
            6.0,
        );
        dogfight.patrol(
            Vec3::new(135.0, -22.0, 42.0),
            Vec3::new(-135.0, 24.0, -40.0),
            Vec3::new(0.0, -22.0, -14.0),
            41.0,
            19.0,
        );
    }

    // Crisscrossing dogfight tracers & flak bursts along the fighter furball between the supercarriers
    for k in 0..8 {
        let kf = k as f32;
        let ta = frac(u * 0.55 + kf * 0.125);
        let tb = frac(u * 0.52 + kf * 0.125 + 0.08);
        let pa = lane_a.at(0.18 + 0.64 * ta);
        let pb = lane_b.at(0.18 + 0.64 * tb);
        let aim_a = pa + lane_a.heading(0.18 + 0.64 * ta) * 34.0;
        let aim_b = pb + lane_b.heading(0.18 + 0.64 * tb) * 34.0;

        fire_salvo(
            &mut s,
            pa,
            aim_a,
            u,
            2,
            4.2,
            kf * 0.19,
            0.22,
            emerald,
            0.34,
            2.4,
            TracerStyle::Plasma,
            BurstStyle::ShieldHit,
            2.8,
        );
        fire_salvo(
            &mut s,
            pb,
            aim_b,
            u,
            2,
            4.5,
            kf * 0.23 + 0.5,
            0.22,
            amber_flak,
            0.34,
            2.5,
            TracerStyle::Ballistic,
            BurstStyle::Explosion,
            3.2,
        );
    }

    // Supercarrier heavy fighter-bomber torpedo & flak exchanges
    fire_missiles(
        &mut s,
        nyx.point(Vec3::new(0.24, -0.10, 0.34)),
        hel.point(Vec3::new(-0.18, 0.12, 0.12)),
        Vec3::new(0.0, 16.0, 14.0),
        u,
        6,
        1.65,
        0.18,
        emerald,
        0.62,
        2.7,
        7.5,
    );
    fire_missiles(
        &mut s,
        hel.point(Vec3::new(-0.22, 0.14, 0.30)),
        nyx.point(Vec3::new(0.20, -0.06, 0.14)),
        Vec3::new(0.0, -15.0, -14.0),
        u,
        6,
        1.75,
        0.54,
        amber_flak,
        0.62,
        2.8,
        7.5,
    );

    // Flak bursts & explosions crackling across the fighter screen
    let flak_spots = [
        (Vec3::new(-18.0, 14.0, 12.0), 0.12, 6.2),
        (Vec3::new(12.0, -6.0, 16.0), 0.37, 6.8),
        (Vec3::new(-4.0, 4.0, -12.0), 0.62, 7.4),
        (Vec3::new(24.0, 12.0, -8.0), 0.84, 5.8),
        (Vec3::new(-28.0, -12.0, 4.0), 0.49, 6.0),
    ];
    for (idx, (pos, seed, rad)) in flak_spots.iter().enumerate() {
        let cycle = frac(u * 3.0 + *seed);
        let env = (cycle * PI).sin().powf(1.6);
        let p = *pos + Vec3::new((u * 3.0 + idx as f32).sin() * 5.0, (u * 2.0 + idx as f32).cos() * 3.0, 0.0);
        if idx < 3 {
            s.burst_with_light(
                p,
                *rad * (0.65 + 0.55 * env),
                amber_flak,
                2.7 * env,
                cycle,
                BurstStyle::Explosion,
                52.0,
                1.45,
            );
        } else {
            s.burst(
                p,
                *rad * (0.65 + 0.55 * env),
                amber_flak,
                2.5 * env,
                cycle,
                BurstStyle::Explosion,
            );
        }
    }

    // Local lighting on Nyx & Hel decks
    s.light(nyx.point(Vec3::new(0.28, 0.18, 0.20)), 58.0, emerald * 2.1);
    s.light(nyx.point(Vec3::new(0.22, -0.14, -0.22)), 52.0, amber_flak * 1.8);
    s.light(hel.point(Vec3::new(-0.26, 0.18, 0.22)), 58.0, amber_flak * 2.2);
    s.light(hel.point(Vec3::new(-0.22, -0.12, -0.18)), 52.0, ice_cyan * 1.7);

    s
}

/// 30. Molden Heath Marauder Last Stand — Lone golden Apocalypse in Bastion over a selene moon sweeping twin lasers at Angel Cartel pack.
pub fn bastion_stand(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-74.0, 32.0, 146.0).lerp(Vec3::new(48.0, 16.0, 142.0), u),
            Vec3::new(-4.0, 2.0, 0.0).lerp(Vec3::new(2.0, -2.0, 2.0), u),
            38.0,
            -0.11 + 0.20 * u,
        ),
        sun: Vec3::new(-0.78, 0.28, -0.56),
        sunlight: Vec3::new(9.8, 6.6, 3.2),
        sun_glare: 0.84,
        disc: 0.052,
        spectral_type: "amber",
        ambient: Vec3::new(0.15, 0.14, 0.19),
        bounce: Vec3::new(0.20, 0.15, 0.11),
        fill_axis: Vec3::new(0.70, -0.22, 0.68),
        sky: "a07",
        sky_tint: Vec3::new(0.95, 0.78, 0.58),
        sky_yaw: 0.44,
        stars: 1.02,
        exposure: 1.08,
        bloom: 0.175,
        shadow_center: Vec3::ZERO,
        shadow_size: 130.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Cratered selene moon horizon sweeping below the stand
    s.planet(
        "selene",
        Vec3::new(620.0, -1620.0, -2280.0),
        1480.0,
        Vec3::new(0.08, -0.24 + 0.018 * u, -0.32),
        None,
        Some(Vec3::new(1.04, 0.94, 0.84)),
        1.08,
    );

    let gold = Vec3::new(1.0, 0.78, 0.26);
    let angel_orange = Vec3::new(1.0, 0.48, 0.14);

    // Lone golden Apocalypse locked immobile in Bastion Mode
    let apoc = Ship::spawn(
        &mut s,
        "apocalypse",
        Vec3::new(0.0, 4.0, 0.0),
        34.0,
        Vec3::new(0.03, -0.42 + 0.06 * (u * PI).sin(), -0.07),
        5.8,
    );

    // Circling Angel Cartel pack (Machariel x2, Cynabal x2, Dramiel x3)
    let circle = |r: f32, a0: f32, spd: f32, y0: f32, y_amp: f32| -> (Vec3, Vec3) {
        let a = a0 + u * spd;
        let p = Vec3::new(a.cos() * r, y0 + (a * 1.2).sin() * y_amp, a.sin() * r);
        let v = Vec3::new(-a.sin() * r * spd, (a * 1.2).cos() * y_amp * 1.2 * spd, a.cos() * r * spd);
        (p, v)
    };

    let (m1p, m1v) = circle(68.0, 0.35, 0.64, 14.0, 8.0);
    let mach1 = Ship::spawn(&mut s, "machariel", m1p, 22.0, aim_rot(m1v, -0.30), 4.4);

    let (m2p, m2v) = circle(74.0, 3.25, 0.58, -10.0, 9.0);
    let mach2 = Ship::spawn(&mut s, "machariel", m2p, 21.0, aim_rot(m2v, -0.26), 4.2);

    let (c1p, c1v) = circle(52.0, 1.75, 0.96, 18.0, 10.0);
    let cyna1 = Ship::spawn(&mut s, "cynabal", c1p, 12.0, aim_rot(c1v, -0.38), 4.2);

    let (c2p, c2v) = circle(56.0, 4.85, 0.92, -14.0, 8.0);
    let cyna2 = Ship::spawn(&mut s, "cynabal", c2p, 11.5, aim_rot(c2v, 0.34), 4.1);

    let (d1p, d1v) = circle(42.0, 0.95, 1.42, 22.0, 7.0);
    let dram1 = Ship::spawn(&mut s, "dramiel", d1p, 6.0, aim_rot(d1v, -0.45), 4.1);

    let (d2p, d2v) = circle(40.0, 2.85, 1.50, -16.0, 8.0);
    let dram2 = Ship::spawn(&mut s, "dramiel", d2p, 5.8, aim_rot(d2v, 0.42), 4.0);

    let (d3p, d3v) = circle(45.0, 5.55, 1.38, 6.0, 11.0);
    let dram3 = Ship::spawn(&mut s, "dramiel", d3p, 5.6, aim_rot(d3v, -0.40), 4.0);

    // Sweeping twin golden Bastion laser banks (alternating & sweeping targets smoothly)
    let sweep1 = 0.72 + 0.28 * (u * TAU * 3.0).sin();
    let sweep2 = 0.72 + 0.28 * (u * TAU * 3.0 + PI * 0.85).sin();
    fire_beam(
        &mut s,
        apoc.point(Vec3::new(0.22, 0.16, 0.42)),
        mach1.point(Vec3::new(0.0, 0.06, 0.14)),
        gold,
        2.9 * sweep1,
        0.78,
        0.95,
        0.15,
        BeamStyle::Laser,
        BurstStyle::Explosion,
        7.8,
        58.0,
        1.6,
    );
    fire_beam(
        &mut s,
        apoc.point(Vec3::new(0.20, -0.10, 0.36)),
        mach1.point(Vec3::new(-0.14, -0.04, -0.12)),
        gold,
        2.6 * sweep1,
        0.68,
        1.02,
        0.48,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        6.5,
        0.0,
        0.0,
    );
    fire_beam(
        &mut s,
        apoc.point(Vec3::new(-0.22, 0.14, 0.22)),
        cyna1.point(Vec3::new(0.0, 0.04, 0.10)),
        gold,
        2.5 * sweep2,
        0.66,
        1.05,
        0.31,
        BeamStyle::Laser,
        BurstStyle::Explosion,
        5.8,
        48.0,
        1.4,
    );
    fire_beam(
        &mut s,
        apoc.point(Vec3::new(-0.20, -0.10, -0.14)),
        mach2.point(Vec3::new(0.08, 0.06, 0.16)),
        gold,
        2.3 * sweep2,
        0.64,
        0.92,
        0.77,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        6.4,
        48.0,
        1.35,
    );

    // Angel Cartel autocannon tracer storm hammering the Apocalypse's Bastion tank
    fire_salvo(
        &mut s,
        mach1.point(Vec3::new(-0.16, 0.12, 0.48)),
        apoc.point(Vec3::new(0.24, 0.12, 0.24)),
        u,
        7,
        3.2,
        0.06,
        0.12,
        angel_orange,
        0.54,
        2.9,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        6.8,
    );
    fire_salvo(
        &mut s,
        mach2.point(Vec3::new(0.16, 0.12, 0.48)),
        apoc.point(Vec3::new(-0.24, -0.06, -0.18)),
        u,
        7,
        3.0,
        0.39,
        0.12,
        angel_orange,
        0.52,
        2.8,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        6.4,
    );
    fire_salvo(
        &mut s,
        cyna1.point(Vec3::new(0.0, 0.10, 0.62)),
        apoc.point(Vec3::new(-0.14, 0.20, 0.26)),
        u,
        6,
        3.8,
        0.21,
        0.10,
        angel_orange,
        0.40,
        2.5,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        5.0,
    );
    fire_salvo(
        &mut s,
        cyna2.point(Vec3::new(0.0, 0.10, 0.62)),
        apoc.point(Vec3::new(0.16, -0.16, -0.20)),
        u,
        6,
        3.6,
        0.63,
        0.10,
        angel_orange,
        0.38,
        2.4,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        4.8,
    );
    fire_salvo(
        &mut s,
        dram1.point(Vec3::new(0.0, 0.06, 0.78)),
        apoc.point(Vec3::new(0.18, 0.18, 0.12)),
        u,
        5,
        4.4,
        0.14,
        0.08,
        angel_orange,
        0.28,
        2.1,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        3.4,
    );
    fire_salvo(
        &mut s,
        dram2.point(Vec3::new(0.0, 0.06, 0.78)),
        apoc.point(Vec3::new(-0.18, -0.14, 0.10)),
        u,
        5,
        4.6,
        0.52,
        0.08,
        angel_orange,
        0.28,
        2.1,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        3.4,
    );
    fire_salvo(
        &mut s,
        dram3.point(Vec3::new(0.0, 0.06, 0.78)),
        apoc.point(Vec3::new(0.08, 0.06, -0.32)),
        u,
        5,
        4.2,
        0.81,
        0.08,
        angel_orange,
        0.28,
        2.0,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        3.4,
    );

    // Bastion heat-glow & golden hull rim lights
    s.burst_with_light(
        apoc.point(Vec3::new(0.0, 0.12, 0.05)),
        11.0,
        gold,
        1.65 + 0.35 * (u * TAU * 4.0).sin(),
        frac(u * 2.5),
        BurstStyle::ShieldHit,
        66.0,
        1.7,
    );
    s.light(apoc.point(Vec3::new(0.35, 0.24, 0.38)), 56.0, gold * 2.2);
    s.light(apoc.point(Vec3::new(-0.32, 0.18, -0.26)), 54.0, angel_orange * 1.9);
    s.light(mach1.point(Vec3::new(-0.24, 0.14, 0.34)), 46.0, angel_orange * 1.8);
    s.light(mach2.point(Vec3::new(0.24, 0.12, 0.34)), 44.0, angel_orange * 1.7);

    s
}

/// 31. Rancer Lowsec Ambush — Caldari stargate camp catching a tackled Charon in an interdictor flare.
pub fn gate_camp(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(64.0, 38.0, 174.0).lerp(Vec3::new(-32.0, 16.0, 162.0), u),
            Vec3::new(-6.0, 0.0, -4.0).lerp(Vec3::new(6.0, -2.0, 4.0), u),
            41.0,
            0.12 - 0.20 * u,
        ),
        sun: Vec3::new(-0.62, 0.32, -0.72),
        sunlight: Vec3::new(4.9, 5.6, 7.8),
        sun_glare: 0.54,
        disc: 0.024,
        spectral_type: "blue",
        ambient: Vec3::new(0.11, 0.15, 0.24),
        bounce: Vec3::new(0.14, 0.18, 0.28),
        fill_axis: Vec3::new(0.54, -0.24, 0.81),
        sky: "c03",
        sky_tint: Vec3::new(0.74, 0.78, 0.96),
        sky_yaw: 0.41,
        stars: 1.32,
        exposure: 1.08,
        bloom: 0.178,
        shadow_center: Vec3::new(0.0, 0.0, -6.0),
        shadow_size: 155.0,
        seconds: u * 41.0,
        ..Default::default()
    };

    let gate_azure = Vec3::new(0.24, 0.72, 1.0);
    let dictor_teal = Vec3::new(0.18, 0.96, 0.84);
    let art_orange = Vec3::new(1.0, 0.50, 0.15);
    let missile_gold = Vec3::new(1.0, 0.68, 0.28);

    // Caldari stargate with glowing azure event horizon
    let gate = Ship::spawn(
        &mut s,
        "gate_caldari",
        Vec3::new(-54.0, 4.0, -34.0),
        56.0,
        Vec3::new(0.04, 0.64, -0.06),
        4.8,
    );
    let gate_core = gate.point(Vec3::new(0.0, 0.0, 0.02));
    s.burst_with_light(
        gate_core,
        20.0,
        gate_azure,
        2.9 + 0.35 * (u * TAU * 3.0).sin(),
        u * 2.4,
        BurstStyle::CynoFlare,
        95.0,
        1.9,
    );

    // Tackled Charon freighter struggling away from the gate in a turquoise interdictor flare
    let charon = Ship::spawn(
        &mut s,
        "charon",
        Vec3::new(6.0 + 9.0 * u, -2.0 - 1.5 * u, 14.0 + 8.0 * u),
        32.0,
        Vec3::new(-0.03, 0.78, 0.08 + 0.06 * u),
        3.8,
    );
    let tackle_flare = charon.point(Vec3::new(0.0, 0.06, 0.08));
    s.burst_with_light(
        tackle_flare,
        16.0,
        dictor_teal,
        2.3 + 0.40 * (u * TAU * 4.5).sin(),
        u * 3.6,
        BurstStyle::CynoFlare,
        74.0,
        1.65,
    );
    s.burst(
        tackle_flare,
        14.0,
        dictor_teal,
        1.9,
        frac(u * 2.8),
        BurstStyle::ShieldHit,
    );

    // Gatecamp pirates circling and converging on the Charon
    let mach = Ship::spawn(
        &mut s,
        "machariel",
        Vec3::new(56.0 - 10.0 * u, 20.0 - 5.0 * u, 2.0 + 18.0 * u),
        20.0,
        aim_rot(Vec3::new(-10.0, -5.0, 18.0), -0.26),
        4.5,
    );
    let tempest = Ship::spawn(
        &mut s,
        "tempest",
        Vec3::new(48.0 - 12.0 * u, -22.0 + 6.0 * u, -16.0 + 22.0 * u),
        19.5,
        aim_rot(Vec3::new(-12.0, 6.0, 22.0), 0.24),
        4.4,
    );
    let cane = Ship::spawn(
        &mut s,
        "hurricane",
        Vec3::new(14.0 + 14.0 * u, 28.0 - 8.0 * u, 48.0 - 16.0 * u),
        13.0,
        aim_rot(Vec3::new(14.0, -8.0, -16.0), -0.28),
        4.3,
    );
    let cyna = Ship::spawn(
        &mut s,
        "cynabal",
        Vec3::new(-12.0 + 24.0 * u, -20.0 + 10.0 * u, 52.0 - 18.0 * u),
        11.5,
        aim_rot(Vec3::new(24.0, 10.0, -18.0), 0.34),
        4.2,
    );
    let dram1 = Ship::spawn(
        &mut s,
        "dramiel",
        Vec3::new(34.0 - 26.0 * u, 16.0 - 12.0 * u, 42.0 - 24.0 * u),
        6.0,
        aim_rot(Vec3::new(-26.0, -12.0, -24.0), -0.42),
        4.2,
    );
    let dram2 = Ship::spawn(
        &mut s,
        "dramiel",
        Vec3::new(-8.0 + 28.0 * u, 12.0 - 14.0 * u, 36.0 + 14.0 * u),
        5.6,
        aim_rot(Vec3::new(28.0, -14.0, 14.0), 0.38),
        4.1,
    );

    // Turquoise warp-disruptor / tackle tether from Cynabal holding the Charon
    s.beam(
        cyna.point(Vec3::new(0.0, 0.08, 0.65)),
        charon.point(Vec3::new(-0.14, -0.10, 0.24)),
        dictor_teal,
        1.75,
        0.46,
        0.85,
        0.30,
        BeamStyle::WarpPillar,
    );

    // Pirate artillery & missile fire tearing into the Charon
    fire_salvo(
        &mut s,
        mach.point(Vec3::new(-0.18, 0.14, 0.44)),
        charon.point(Vec3::new(0.22, 0.14, 0.20)),
        u,
        6,
        2.8,
        0.09,
        0.13,
        art_orange,
        0.60,
        3.0,
        TracerStyle::Ballistic,
        BurstStyle::Explosion,
        7.5,
    );
    fire_salvo(
        &mut s,
        tempest.point(Vec3::new(-0.16, 0.16, 0.42)),
        charon.point(Vec3::new(0.24, -0.10, -0.16)),
        u,
        6,
        2.6,
        0.44,
        0.13,
        art_orange,
        0.58,
        2.9,
        TracerStyle::Ballistic,
        BurstStyle::Explosion,
        7.0,
    );
    fire_salvo(
        &mut s,
        cane.point(Vec3::new(0.0, 0.14, 0.56)),
        charon.point(Vec3::new(0.08, 0.22, 0.30)),
        u,
        6,
        3.4,
        0.26,
        0.10,
        art_orange,
        0.44,
        2.6,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        5.5,
    );
    fire_salvo(
        &mut s,
        cyna.point(Vec3::new(0.0, 0.10, 0.60)),
        charon.point(Vec3::new(-0.18, -0.12, 0.34)),
        u,
        6,
        3.8,
        0.62,
        0.09,
        art_orange,
        0.38,
        2.4,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        4.6,
    );
    fire_salvo(
        &mut s,
        dram1.point(Vec3::new(0.0, 0.06, 0.78)),
        charon.point(Vec3::new(0.16, 0.14, 0.42)),
        u,
        5,
        4.4,
        0.18,
        0.08,
        art_orange,
        0.28,
        2.1,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        3.4,
    );
    fire_salvo(
        &mut s,
        dram2.point(Vec3::new(0.0, 0.06, 0.78)),
        charon.point(Vec3::new(-0.20, 0.08, 0.14)),
        u,
        5,
        4.2,
        0.74,
        0.08,
        art_orange,
        0.28,
        2.1,
        TracerStyle::Ballistic,
        BurstStyle::ShieldHit,
        3.4,
    );

    // Hurricane & Tempest missile volleys curving into the freighter
    fire_missiles(
        &mut s,
        tempest.point(Vec3::new(-0.10, 0.22, 0.34)),
        charon.point(Vec3::new(0.18, 0.04, -0.28)),
        Vec3::new(8.0, -14.0, 12.0),
        u,
        5,
        1.7,
        0.31,
        missile_gold,
        0.54,
        2.6,
        6.5,
    );
    fire_missiles(
        &mut s,
        cane.point(Vec3::new(0.12, 0.20, 0.32)),
        charon.point(Vec3::new(0.12, 0.18, -0.05)),
        Vec3::new(-6.0, 14.0, 10.0),
        u,
        5,
        1.9,
        0.69,
        missile_gold,
        0.48,
        2.4,
        5.8,
    );

    // Fiery explosions breaking across Charon's cargo hull
    let exp_p = 0.70 + 0.45 * (u * TAU * 3.0).sin().abs();
    s.burst_with_light(
        charon.point(Vec3::new(0.22, 0.12, 0.14)),
        8.2,
        art_orange,
        2.4 * exp_p,
        u * 4.0,
        BurstStyle::Explosion,
        58.0,
        1.5,
    );
    s.light(mach.point(Vec3::new(-0.26, 0.16, 0.34)), 48.0, art_orange * 1.9);
    s.light(tempest.point(Vec3::new(-0.24, 0.14, 0.32)), 46.0, art_orange * 1.8);
    s.light(charon.point(Vec3::new(-0.26, 0.14, -0.26)), 54.0, gate_azure * 1.6);

    s
}

/// 32. Delve Blood Raider Raid — Bhaalgorn + Ashimmu + Armageddon draining a listing Apocalypse with blood-red energy-vamp tethers.
pub fn blood_harvest(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-44.0, 34.0, 154.0).lerp(Vec3::new(50.0, 10.0, 144.0), u),
            Vec3::new(0.0, 0.0, 0.0).lerp(Vec3::new(-2.0, -3.0, 2.0), u),
            39.0,
            -0.14 + 0.24 * u,
        ),
        sun: Vec3::new(-0.62, 0.24, -0.75),
        sunlight: Vec3::new(8.6, 3.4, 1.8),
        sun_glare: 0.72,
        disc: 0.042,
        spectral_type: "ember",
        ambient: Vec3::new(0.15, 0.08, 0.09),
        bounce: Vec3::new(0.20, 0.07, 0.06),
        fill_axis: Vec3::new(0.60, -0.26, 0.76),
        sky: "a02",
        sky_tint: Vec3::new(1.02, 0.50, 0.36),
        sky_lift: Vec3::new(0.008, 0.002, 0.001),
        sky_yaw: 0.36,
        stars: 1.08,
        exposure: 1.07,
        bloom: 0.184,
        shadow_center: Vec3::ZERO,
        shadow_size: 135.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    let blood_vamp = Vec3::new(1.38, 0.12, 0.16);
    let crimson_laser = Vec3::new(1.25, 0.20, 0.14);
    let amarr_gold = Vec3::new(1.0, 0.76, 0.26);
    let fire = Vec3::new(1.0, 0.38, 0.12);

    // Listing, crippled golden Apocalypse dead-center
    let apoc = Ship::spawn(
        &mut s,
        "apocalypse",
        Vec3::new(0.0 + 3.0 * u, -2.0 - 3.0 * u, 2.0),
        34.0,
        Vec3::new(0.12 + 0.07 * u, -0.34 + 0.08 * u, 0.26 + 0.14 * u),
        3.4,
    );

    // Blood Raider predators flanking & circling closely
    let bhaal1 = Ship::spawn(
        &mut s,
        "bhaalgorn",
        Vec3::new(-48.0 + 6.0 * u, 16.0 - 4.0 * u, 16.0 - 12.0 * u),
        24.0,
        aim_rot(apoc.pos - Vec3::new(-48.0, 16.0, 16.0), -0.18),
        5.1,
    );
    let bhaal2 = Ship::spawn(
        &mut s,
        "bhaalgorn",
        Vec3::new(46.0 - 8.0 * u, -14.0 + 5.0 * u, 24.0 - 14.0 * u),
        23.0,
        aim_rot(apoc.pos - Vec3::new(46.0, -14.0, 24.0), 0.20),
        5.0,
    );
    let ash1 = Ship::spawn(
        &mut s,
        "ashimmu",
        Vec3::new(-28.0 + 10.0 * u, -20.0 + 6.0 * u, 36.0 - 10.0 * u),
        13.5,
        aim_rot(apoc.pos - Vec3::new(-28.0, -20.0, 36.0), 0.26),
        4.9,
    );
    let ash2 = Ship::spawn(
        &mut s,
        "ashimmu",
        Vec3::new(34.0 - 6.0 * u, 22.0 - 6.0 * u, -16.0 + 14.0 * u),
        13.0,
        aim_rot(apoc.pos - Vec3::new(34.0, 22.0, -16.0), -0.24),
        4.8,
    );
    let geddon = Ship::spawn(
        &mut s,
        "armageddon",
        Vec3::new(-18.0 + 10.0 * u, 18.0 - 2.0 * u, -48.0 + 12.0 * u),
        23.0,
        aim_rot(apoc.pos - Vec3::new(-18.0, 18.0, -48.0), -0.10),
        4.6,
    );

    // Amarr Omen & Punisher escorts diving in to break the ambush
    let omen = Ship::spawn(
        &mut s,
        "omen",
        Vec3::new(52.0 - 38.0 * u, 26.0 - 18.0 * u, 42.0 - 16.0 * u),
        12.5,
        aim_rot(Vec3::new(-38.0, -18.0, -16.0), -0.34),
        4.5,
    );
    let pun1 = Ship::spawn(
        &mut s,
        "punisher",
        Vec3::new(-44.0 + 36.0 * u, 24.0 - 16.0 * u, 46.0 - 20.0 * u),
        5.8,
        aim_rot(Vec3::new(36.0, -16.0, -20.0), 0.36),
        4.4,
    );
    let pun2 = Ship::spawn(
        &mut s,
        "punisher",
        Vec3::new(40.0 - 34.0 * u, -24.0 + 16.0 * u, 46.0 - 18.0 * u),
        5.5,
        aim_rot(Vec3::new(-34.0, 16.0, -18.0), -0.38),
        4.3,
    );

    // Pulsing blood-red Disintegrator energy-vamp / nosferatu tethers siphoning the Apocalypse
    let vamp_p1 = 0.78 + 0.28 * (u * TAU * 4.0).sin();
    let vamp_p2 = 0.78 + 0.28 * (u * TAU * 4.0 + 2.0).sin();
    let vamp_p3 = 0.75 + 0.30 * (u * TAU * 4.5 + 1.0).cos();

    fire_beam(
        &mut s,
        bhaal1.point(Vec3::new(0.0, 0.08, 0.78)),
        apoc.point(Vec3::new(-0.24, 0.14, 0.22)),
        blood_vamp,
        2.5 * vamp_p1,
        0.92,
        1.1,
        0.12,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        7.5,
        62.0,
        1.65,
    );
    fire_beam(
        &mut s,
        bhaal2.point(Vec3::new(0.0, 0.06, 0.78)),
        apoc.point(Vec3::new(0.24, -0.10, 0.16)),
        blood_vamp,
        2.4 * vamp_p2,
        0.88,
        1.15,
        0.44,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        7.2,
        58.0,
        1.55,
    );
    fire_beam(
        &mut s,
        ash1.point(Vec3::new(0.0, 0.06, 0.76)),
        apoc.point(Vec3::new(-0.18, -0.14, 0.34)),
        blood_vamp,
        2.0 * vamp_p3,
        0.64,
        1.25,
        0.71,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        5.2,
        46.0,
        1.35,
    );
    fire_beam(
        &mut s,
        ash2.point(Vec3::new(0.0, 0.06, 0.76)),
        apoc.point(Vec3::new(0.18, 0.18, -0.22)),
        blood_vamp,
        1.95 * vamp_p1,
        0.60,
        1.22,
        0.29,
        BeamStyle::Disintegrator,
        BurstStyle::ShieldHit,
        5.0,
        44.0,
        1.3,
    );

    // Crimson pulse laser bursts from Bhaalgorns & Armageddon
    let las_p1 = 0.68 + 0.32 * (u * TAU * 3.5).cos();
    let las_p2 = 0.68 + 0.32 * (u * TAU * 3.5 + 1.9).sin();
    fire_beam(
        &mut s,
        bhaal1.point(Vec3::new(0.20, 0.14, 0.44)),
        apoc.point(Vec3::new(-0.22, 0.02, -0.06)),
        crimson_laser,
        2.2 * las_p1,
        0.58,
        0.95,
        0.55,
        BeamStyle::Laser,
        BurstStyle::Explosion,
        6.5,
        50.0,
        1.45,
    );
    fire_beam(
        &mut s,
        geddon.point(Vec3::new(0.16, 0.12, 0.56)),
        apoc.point(Vec3::new(-0.08, 0.16, -0.34)),
        crimson_laser,
        2.1 * las_p2,
        0.62,
        0.90,
        0.82,
        BeamStyle::Laser,
        BurstStyle::Explosion,
        6.8,
        48.0,
        1.4,
    );

    // Defending Amarr escort golden lasers diving onto the Blood Raiders
    fire_beam(
        &mut s,
        omen.point(Vec3::new(0.0, 0.10, 0.68)),
        bhaal2.point(Vec3::new(0.14, 0.12, 0.18)),
        amarr_gold,
        2.1 * las_p1,
        0.48,
        1.05,
        0.18,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        5.2,
        44.0,
        1.25,
    );
    fire_beam(
        &mut s,
        pun1.point(Vec3::new(0.0, 0.06, 0.78)),
        bhaal1.point(Vec3::new(0.16, 0.10, 0.24)),
        amarr_gold,
        1.65 * las_p2,
        0.28,
        1.18,
        0.64,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        3.4,
        0.0,
        0.0,
    );
    fire_beam(
        &mut s,
        pun2.point(Vec3::new(0.0, 0.06, 0.78)),
        ash1.point(Vec3::new(0.12, 0.06, 0.20)),
        amarr_gold,
        1.6 * las_p1,
        0.28,
        1.20,
        0.39,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        3.2,
        0.0,
        0.0,
    );

    // Secondary explosion venting from the listing Apocalypse + crimson ambient hull lights
    let vent = 0.65 + 0.50 * (u * TAU * 2.8 + 0.7).sin().abs();
    s.burst_with_light(
        apoc.point(Vec3::new(0.10, 0.14, 0.04)),
        7.4,
        fire,
        2.1 * vent,
        u * 3.5,
        BurstStyle::Explosion,
        54.0,
        1.45,
    );
    s.light(bhaal1.point(Vec3::new(0.0, 0.14, 0.65)), 50.0, blood_vamp * 2.1);
    s.light(bhaal2.point(Vec3::new(0.0, 0.14, 0.65)), 48.0, blood_vamp * 2.0);
    s.light(omen.point(Vec3::new(0.0, 0.12, 0.56)), 40.0, amarr_gold * 1.7);

    s
}

/// 33. Domain Sansha's Nation Incursion — Spiky Nightmare pair emerging from an incursion rift sweeping white-gold tachyons at defended Raven + Ab2.
pub fn incursion(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-52.0, 40.0, 174.0).lerp(Vec3::new(46.0, 18.0, 158.0), u),
            Vec3::new(-4.0, 2.0, 0.0).lerp(Vec3::new(6.0, -2.0, -4.0), u),
            40.0,
            0.10 - 0.20 * u,
        ),
        sun: Vec3::new(-0.54, 0.36, -0.76),
        sunlight: Vec3::new(6.4, 6.1, 3.6),
        sun_glare: 0.64,
        disc: 0.032,
        spectral_type: "amber",
        ambient: Vec3::new(0.14, 0.16, 0.11),
        bounce: Vec3::new(0.16, 0.18, 0.12),
        fill_axis: Vec3::new(0.56, -0.22, 0.80),
        sky: "g02",
        sky_tint: Vec3::new(0.92, 0.94, 0.68),
        sky_lift: Vec3::new(0.005, 0.007, 0.002),
        sky_yaw: 0.26,
        stars: 0.92,
        exposure: 1.07,
        bloom: 0.178,
        shadow_center: Vec3::ZERO,
        shadow_size: 145.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    let rift_olive = Vec3::new(0.68, 1.02, 0.28);
    let tachyon_wg = Vec3::new(1.05, 0.94, 0.66);
    let logi_cyan = Vec3::new(0.32, 0.92, 1.15);
    let missile_ice = Vec3::new(0.46, 0.86, 1.0);
    let amarr_gold = Vec3::new(1.0, 0.78, 0.32);

    // Eerie green-amber Sansha Incursion rift in the left-rear pocket
    let rift_pos = Vec3::new(-68.0, 12.0, -24.0);
    let rift_pulse = 0.84 + 0.22 * (u * TAU * 3.5).sin();
    s.burst_with_light(
        rift_pos,
        24.0,
        rift_olive,
        3.3 * rift_pulse,
        u * 2.8,
        BurstStyle::CynoFlare,
        96.0,
        2.0,
    );
    s.beam(
        rift_pos + Vec3::new(0.0, -76.0, 0.0),
        rift_pos + Vec3::new(0.0, 82.0, 0.0),
        rift_olive,
        2.1 * rift_pulse,
        2.4,
        0.58,
        0.18,
        BeamStyle::WarpPillar,
    );

    // Spiky Sansha Nightmare pair surging out of the incursion rift
    let nm1 = Ship::spawn(
        &mut s,
        "nightmare",
        Vec3::new(-48.0 + 18.0 * u, 16.0 - 4.0 * u, -8.0 + 12.0 * u),
        27.0,
        Vec3::new(0.04, 1.32, -0.14),
        5.2,
    );
    let nm2 = Ship::spawn(
        &mut s,
        "nightmare",
        Vec3::new(-52.0 + 16.0 * u, -14.0 + 5.0 * u, 14.0 - 6.0 * u),
        25.5,
        Vec3::new(-0.05, 1.56, 0.12),
        5.0,
    );

    // Defending fleet: Raven + Ab2 holding the line, sustained by two Caldari logistics cruisers (cc3)
    let raven = Ship::spawn(
        &mut s,
        "raven",
        Vec3::new(34.0 - 6.0 * u, 14.0 - 2.0 * u, 12.0 + 6.0 * u),
        22.0,
        Vec3::new(-0.03, -1.68, 0.10),
        4.4,
    );
    let ab2 = Ship::spawn(
        &mut s,
        "ab2",
        Vec3::new(30.0 - 5.0 * u, -16.0 + 3.0 * u, -4.0 + 8.0 * u),
        21.5,
        Vec3::new(0.04, -1.42, -0.08),
        4.5,
    );
    let logi1 = Ship::spawn(
        &mut s,
        "cc3",
        Vec3::new(64.0 - 4.0 * u, 24.0 - 4.0 * u, -12.0 + 8.0 * u),
        13.5,
        aim_rot(raven.pos - Vec3::new(64.0, 24.0, -12.0), 0.14),
        4.3,
    );
    let logi2 = Ship::spawn(
        &mut s,
        "cc3",
        Vec3::new(62.0 - 5.0 * u, -22.0 + 4.0 * u, 20.0 - 6.0 * u),
        13.5,
        aim_rot(ab2.pos - Vec3::new(62.0, -22.0, 20.0), -0.14),
        4.3,
    );

    // Nightmare brilliant white-gold tachyon Laser beams sweeping the defending battleships
    let tp1 = 0.78 + 0.24 * (u * TAU * 3.0).sin();
    let tp2 = 0.76 + 0.26 * (u * TAU * 3.0 + 1.7).cos();
    fire_beam(
        &mut s,
        nm1.point(Vec3::new(0.18, 0.16, 0.62)),
        raven.point(Vec3::new(-0.20, 0.12, 0.20)),
        tachyon_wg,
        2.9 * tp1,
        0.82,
        0.96,
        0.14,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        8.2,
        62.0,
        1.65,
    );
    fire_beam(
        &mut s,
        nm1.point(Vec3::new(-0.18, -0.10, 0.56)),
        raven.point(Vec3::new(-0.16, -0.06, -0.18)),
        tachyon_wg,
        2.5 * tp2,
        0.68,
        1.04,
        0.48,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        6.8,
        0.0,
        0.0,
    );
    fire_beam(
        &mut s,
        nm2.point(Vec3::new(0.18, 0.14, 0.60)),
        ab2.point(Vec3::new(-0.22, 0.10, 0.22)),
        tachyon_wg,
        2.8 * tp2,
        0.80,
        0.92,
        0.31,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        8.0,
        60.0,
        1.6,
    );
    fire_beam(
        &mut s,
        nm2.point(Vec3::new(-0.16, -0.12, 0.56)),
        ab2.point(Vec3::new(-0.18, -0.12, -0.14)),
        tachyon_wg,
        2.4 * tp1,
        0.66,
        1.02,
        0.72,
        BeamStyle::Laser,
        BurstStyle::Explosion,
        6.4,
        0.0,
        0.0,
    );

    // Cyan Beam::repair shield-transfer beams from logistics cruisers sustaining Raven & Ab2!
    let rep_p1 = 0.85 + 0.18 * (u * TAU * 4.0).sin();
    let rep_p2 = 0.85 + 0.18 * (u * TAU * 4.0 + 1.5).cos();
    let repair_links = [
        (
            logi1.point(Vec3::new(0.14, 0.10, 0.66)),
            raven.point(Vec3::new(0.24, 0.14, -0.10)),
            2.1 * rep_p1,
            0.12,
        ),
        (
            logi1.point(Vec3::new(-0.12, -0.08, 0.62)),
            ab2.point(Vec3::new(0.22, 0.16, -0.16)),
            1.8 * rep_p2,
            0.41,
        ),
        (
            logi2.point(Vec3::new(0.14, 0.10, 0.66)),
            ab2.point(Vec3::new(0.24, -0.10, 0.14)),
            2.1 * rep_p2,
            0.67,
        ),
        (
            logi2.point(Vec3::new(-0.12, 0.12, 0.62)),
            raven.point(Vec3::new(0.22, -0.12, 0.18)),
            1.8 * rep_p1,
            0.89,
        ),
    ];
    for (idx, (orig, cont, strn, ph)) in repair_links.iter().enumerate() {
        let mut rep = Beam::repair(*orig, *cont, *strn, *ph);
        rep.width = 0.64;
        s.beams.push(rep);
        if idx == 0 || idx == 2 {
            s.burst_with_light(
                *cont,
                6.2,
                logi_cyan,
                1.65,
                frac(u * 3.0 + *ph),
                BurstStyle::ShieldHit,
                50.0,
                1.45,
            );
        } else {
            s.burst(
                *cont,
                5.2,
                logi_cyan,
                1.4,
                frac(u * 3.0 + *ph),
                BurstStyle::ShieldHit,
            );
        }
    }

    // Defending Raven cruise missiles & Ab2 golden counter-lasers firing back into the Nightmares
    fire_missiles(
        &mut s,
        raven.point(Vec3::new(0.0, 0.22, 0.36)),
        nm1.point(Vec3::new(0.16, 0.10, 0.18)),
        Vec3::new(0.0, 15.0, 14.0),
        u,
        6,
        1.75,
        0.15,
        missile_ice,
        0.56,
        2.7,
        6.5,
    );
    fire_beam(
        &mut s,
        ab2.point(Vec3::new(-0.20, 0.14, 0.42)),
        nm2.point(Vec3::new(0.18, 0.08, 0.22)),
        amarr_gold,
        2.2 * tp1,
        0.56,
        0.94,
        0.58,
        BeamStyle::Laser,
        BurstStyle::ShieldHit,
        6.2,
        48.0,
        1.35,
    );

    // Local hull lighting
    s.light(nm1.point(Vec3::new(0.26, 0.18, 0.56)), 54.0, tachyon_wg * 2.1);
    s.light(nm2.point(Vec3::new(0.26, 0.16, 0.54)), 52.0, tachyon_wg * 2.0);
    s.light(logi1.point(Vec3::new(0.0, 0.14, 0.52)), 44.0, logi_cyan * 1.8);
    s.light(logi2.point(Vec3::new(0.0, 0.14, 0.52)), 44.0, logi_cyan * 1.8);

    s
}

/// 34: Echoes of Anoikis — J-Space Shattered Wormhole
/// Sisters of EVE fleet banking hard through a luminous wormhole rift under Sleeper & Drifter fire.
pub fn echoes_of_anoikis(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-126.0, 34.0, 152.0).lerp(Vec3::new(42.0, -14.0, 158.0), u),
            Vec3::new(-4.0, 2.0, -6.0).lerp(Vec3::new(8.0, -2.0, 2.0), u),
            41.0,
            -0.14 + 0.26 * u,
        ),
        sun: Vec3::new(-0.52, 0.28, -0.80),
        sunlight: Vec3::new(4.2, 6.9, 9.6),
        sun_glare: 0.72,
        disc: 0.032,
        spectral_type: "blue",
        ambient: Vec3::new(0.11, 0.22, 0.34),
        bounce: Vec3::new(0.14, 0.28, 0.44),
        fill_axis: Vec3::new(0.64, -0.22, 0.72),
        sky: "j02",
        sky_tint: Vec3::new(0.84, 1.02, 1.18),
        sky_yaw: 0.34 + 0.04 * u,
        sky_lift: Vec3::new(0.004, 0.010, 0.016),
        stars: 1.38,
        exposure: 1.09,
        bloom: 0.175,
        shadow_center: Vec3::new(4.0, 0.0, -8.0),
        shadow_size: 140.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Luminous Shattered Wormhole Rift behind the SOE breakthrough vector
    let rift = Vec3::new(-58.0, 16.0, -92.0);
    s.burst_with_light(
        rift,
        36.0 + 3.0 * (u * TAU * 1.5).sin(),
        Vec3::new(0.36, 0.94, 1.38),
        2.35,
        u * 0.9,
        BurstStyle::CynoFlare,
        220.0,
        1.15,
    );
    s.burst(
        rift + Vec3::new(2.0, -1.5, 4.0),
        22.0,
        Vec3::new(0.62, 0.48, 1.42),
        1.75,
        (u * 1.4 + 0.3).fract(),
        BurstStyle::CynoFlare,
    );
    s.burst(
        rift + Vec3::new(0.0, 0.0, 6.0),
        31.0,
        Vec3::new(0.42, 1.08, 1.45),
        1.25,
        (u * 2.4).fract(),
        BurstStyle::ShieldHit,
    );

    // Sisters of EVE task force banking hard out of the rift
    let nestor_pos = Vec3::new(-30.0, -8.0, -12.0).lerp(Vec3::new(16.0, 4.0, 22.0), u)
        + Vec3::new(0.0, 5.5 * (u * PI).sin(), 0.0);
    let nestor_dir = Vec3::new(46.0, 12.0 + 5.5 * PI * (u * PI).cos(), 34.0).normalize();

    let stratios_pos = Vec3::new(-12.0, 14.0, 22.0).lerp(Vec3::new(42.0, 2.0, 8.0), u)
        + Vec3::new(0.0, 4.0 * (u * PI + 0.4).sin(), 7.0 * (u * PI).sin());
    let stratios_dir = Vec3::new(54.0, -12.0, -14.0 + 7.0 * PI * (u * PI).cos()).normalize();

    let astero1_pos = nestor_pos + Vec3::new(-16.0 + 18.0 * u, 13.0 - 4.0 * u, 18.0 - 6.0 * u);
    let astero1_dir = (nestor_dir + Vec3::new(0.28, -0.06, -0.10)).normalize();

    let astero2_pos = stratios_pos + Vec3::new(-18.0 + 12.0 * u, -12.0 + 6.0 * u, 16.0 - 10.0 * u);
    let astero2_dir = (stratios_dir + Vec3::new(0.15, 0.14, -0.16)).normalize();

    add_ship(&mut s, "nestor", nestor_pos, 26.0, nestor_dir, -0.32 + 0.16 * u, 4.2, 0.72);
    add_ship(&mut s, "stratios", stratios_pos, 16.5, stratios_dir, -0.44 + 0.14 * u, 4.4, 0.84);
    add_ship(&mut s, "astero", astero1_pos, 6.2, astero1_dir, -0.52 + 0.24 * u, 3.8, 0.90);
    add_ship(&mut s, "astero", astero2_pos, 5.6, astero2_dir, 0.36 - 0.18 * u, 3.8, 0.92);

    // Sleeper & Drifter interceptors converging from the dark flank
    let drifter_pos = Vec3::new(72.0 - 20.0 * u, 24.0 - 5.0 * u, -46.0 + 14.0 * u);
    let drifter_dir = (nestor_pos - drifter_pos).normalize();

    let sleeper_bs_pos = Vec3::new(52.0 - 16.0 * u, -22.0 + 9.0 * u, -64.0 + 18.0 * u);
    let sleeper_bs_dir = (stratios_pos - sleeper_bs_pos).normalize();

    let sleeper_cr_pos = Vec3::new(82.0 - 26.0 * u, 4.0 + 9.0 * (u * PI).sin(), -12.0 + 18.0 * u);
    let sleeper_cr_dir = (stratios_pos - sleeper_cr_pos).normalize();

    add_ship(&mut s, "drifter_dd", drifter_pos, 28.0, drifter_dir, 0.18 - 0.14 * u, 5.4, 0.56);
    add_ship(&mut s, "sleeper_bs", sleeper_bs_pos, 22.0, sleeper_bs_dir, -0.22 + 0.18 * u, 4.8, 0.62);
    add_ship(&mut s, "sleeper_cr", sleeper_cr_pos, 14.0, sleeper_cr_dir, 0.28 - 0.22 * u, 4.6, 0.74);

    // Electric-cyan Drifter & Sleeper Laser beams + shield impact bursts
    let cyan_laser = Vec3::new(0.28, 0.98, 1.48);
    let drifter_fire = 0.35 + 0.65 * cycle_pulse(u * 4.5 + 0.1, 0.72);
    let drifter_muzzle = drifter_pos + drifter_dir * 13.0;
    let nestor_hit = nestor_pos + Vec3::new(6.0, 2.5, -5.0);
    s.beam(
        drifter_muzzle,
        nestor_hit,
        cyan_laser,
        2.1 * drifter_fire,
        0.34,
        1.45,
        0.12,
        BeamStyle::Laser,
    );
    s.burst_with_light(
        nestor_hit,
        8.5,
        cyan_laser,
        1.65 * drifter_fire,
        (u * 5.2).fract(),
        BurstStyle::ShieldHit,
        46.0,
        0.95,
    );

    let bs_fire = 0.25 + 0.75 * cycle_pulse(u * 5.2 + 0.55, 0.68);
    let bs_muzzle = sleeper_bs_pos + sleeper_bs_dir * 10.5;
    let stratios_hit = stratios_pos + Vec3::new(3.5, -2.0, -4.5);
    s.beam(
        bs_muzzle,
        stratios_hit,
        Vec3::new(0.36, 1.12, 1.45),
        1.85 * bs_fire,
        0.24,
        1.65,
        0.47,
        BeamStyle::Laser,
    );
    s.burst_with_light(
        stratios_hit,
        6.2,
        Vec3::new(0.36, 1.12, 1.45),
        1.55 * bs_fire,
        (u * 6.0 + 0.3).fract(),
        BurstStyle::ShieldHit,
        36.0,
        0.85,
    );

    let cr_fire = cycle_pulse(u * 6.4 + 0.28, 0.62);
    if cr_fire > 0.02 {
        let cr_muzzle = sleeper_cr_pos + sleeper_cr_dir * 6.5;
        let a1_hit = astero1_pos + Vec3::new(1.5, -0.8, -1.5);
        s.beam(
            cr_muzzle,
            a1_hit,
            cyan_laser,
            1.45 * cr_fire,
            0.16,
            1.8,
            0.78,
            BeamStyle::Laser,
        );
        s.burst(
            a1_hit,
            3.6,
            cyan_laser,
            1.35 * cr_fire,
            (u * 7.5).fract(),
            BurstStyle::ShieldHit,
        );
    }

    // Electric-cyan Plasma bolts from Sleeper/Drifter batteries
    let plasma_emitters = [
        (drifter_muzzle + Vec3::new(-2.0, 2.5, 0.0), nestor_pos + Vec3::new(2.0, -2.0, 3.0)),
        (bs_muzzle + Vec3::new(2.0, -1.5, 0.0), stratios_pos + Vec3::new(-2.0, 2.0, 2.0)),
        (sleeper_cr_pos + sleeper_cr_dir * 5.0, nestor_pos + Vec3::new(-3.0, 4.0, -2.0)),
        (drifter_muzzle + Vec3::new(2.5, -2.0, 1.0), astero2_pos),
    ];
    for (idx, (from, to)) in plasma_emitters.iter().enumerate() {
        for k in 0..4 {
            let phase = (u * 5.8 + idx as f32 * 0.27 + k as f32 * 0.25).fract();
            let head_t = (phase * 1.12).min(1.0);
            let tail_t = (head_t - 0.14).max(0.0);
            let head = from.lerp(*to, head_t);
            let tail = from.lerp(*to, tail_t);
            s.tracer(
                head,
                tail,
                Vec3::new(0.32, 1.08, 1.52),
                0.36,
                2.3,
                TracerStyle::Plasma,
            );
            if phase > 0.88 {
                let imp = (phase - 0.88) / 0.12;
                s.burst(
                    *to,
                    4.2,
                    cyan_laser,
                    1.3 * (1.0 - imp),
                    imp,
                    BurstStyle::ShieldHit,
                );
            }
        }
    }

    // SOE counter-fire warm golden-amber lasers back at the Sleepers
    let soe_gold = Vec3::new(1.42, 0.96, 0.36);
    let nestor_counter = cycle_pulse(u * 4.8 + 0.42, 0.65);
    if nestor_counter > 0.02 {
        let orig = nestor_pos + nestor_dir * 9.0 + Vec3::new(0.0, 2.0, 0.0);
        let hit = sleeper_cr_pos + Vec3::new(-2.0, 1.0, 2.0);
        s.beam(orig, hit, soe_gold, 1.55 * nestor_counter, 0.20, 1.4, 0.21, BeamStyle::Laser);
        s.burst(hit, 4.8, soe_gold, 1.35 * nestor_counter, (u * 5.5).fract(), BurstStyle::ShieldHit);
    }
    let strat_counter = cycle_pulse(u * 5.6 + 0.05, 0.58);
    if strat_counter > 0.02 {
        let orig = stratios_pos + stratios_dir * 6.5;
        let hit = sleeper_bs_pos + Vec3::new(-3.0, 2.0, 3.0);
        s.beam(orig, hit, soe_gold, 1.35 * strat_counter, 0.16, 1.6, 0.64, BeamStyle::Laser);
        s.burst(hit, 4.4, soe_gold, 1.25 * strat_counter, (u * 6.2).fract(), BurstStyle::ShieldHit);
    }

    s.light(nestor_pos + Vec3::new(-8.0, 8.0, 12.0), 58.0, Vec3::new(0.45, 0.95, 1.45));
    s.light(drifter_pos + Vec3::new(-12.0, -4.0, 14.0), 62.0, Vec3::new(0.28, 1.05, 1.55));
    s
}

/// 35: Missile Storm — Venal Guristas Ambush
/// Rattlesnake and twin Gilas unleashing dense corkscrew missile salvos against Caldari defenders.
pub fn missile_storm(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-116.0, 24.0, 168.0).lerp(Vec3::new(56.0, 12.0, 152.0), u),
            Vec3::new(-4.0, 4.0, 0.0).lerp(Vec3::new(10.0, -2.0, -4.0), u),
            42.0,
            0.11 - 0.22 * u,
        ),
        sun: Vec3::new(0.72, 0.34, -0.60),
        sunlight: Vec3::new(5.6, 6.8, 8.8),
        sun_glare: 0.62,
        disc: 0.028,
        spectral_type: "white",
        ambient: Vec3::new(0.15, 0.22, 0.34),
        bounce: Vec3::new(0.16, 0.26, 0.42),
        fill_axis: Vec3::new(-0.55, 0.25, 0.78),
        sky: "c09",
        sky_tint: Vec3::new(0.86, 0.96, 1.14),
        sky_yaw: 0.28 + 0.03 * u,
        stars: 1.24,
        exposure: 1.07,
        bloom: 0.165,
        shadow_center: Vec3::new(0.0, 2.0, 0.0),
        shadow_size: 150.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Frozen tundra world curving below the battle
    s.planet(
        "tundra",
        Vec3::new(1980.0, -3420.0, -3950.0),
        2760.0,
        Vec3::new(0.32, -0.88 + u * 0.055, -0.24),
        Some(Vec3::new(0.08, 0.34, 0.74)),
        Some(Vec3::new(0.68, 0.86, 1.04)),
        0.96,
    );

    // Guristas raiders on the port flank
    let rattle_pos = Vec3::new(-68.0, 11.0, -10.0).lerp(Vec3::new(-44.0, 5.0, 16.0), u);
    let rattle_dir = Vec3::new(0.92, -0.14, 0.36).normalize();

    let gila1_pos = Vec3::new(-46.0, 25.0, 26.0).lerp(Vec3::new(-24.0, 17.0, 14.0), u)
        + Vec3::new(0.0, 3.2 * (u * PI).sin(), 0.0);
    let gila1_dir = Vec3::new(0.94, -0.18, -0.26).normalize();

    let gila2_pos = Vec3::new(-78.0, -14.0, -24.0).lerp(Vec3::new(-52.0, -9.0, -4.0), u);
    let gila2_dir = Vec3::new(0.90, 0.12, 0.42).normalize();

    add_ship(&mut s, "rattlesnake", rattle_pos, 26.0, rattle_dir, -0.18 + 0.08 * u, 4.1, 0.56);
    add_ship(&mut s, "gila", gila1_pos, 14.5, gila1_dir, -0.34 + 0.14 * u, 4.2, 0.74);
    add_ship(&mut s, "gila", gila2_pos, 14.0, gila2_dir, 0.24 - 0.10 * u, 4.0, 0.72);

    // Caldari Navy defenders on the starboard flank
    let raven_pos = Vec3::new(66.0, -4.0, 14.0).lerp(Vec3::new(46.0, 3.0, -16.0), u);
    let raven_dir = (rattle_pos - raven_pos).normalize();

    let bc_pos = Vec3::new(54.0, 19.0, -22.0).lerp(Vec3::new(38.0, 14.0, -10.0), u);
    let bc_dir = (gila1_pos - bc_pos).normalize();

    let merlin_pos = Vec3::new(28.0 - 14.0 * u, -15.0 + 7.0 * (u * TAU).sin(), 30.0 - 18.0 * u);
    let merlin_dir = Vec3::new(-0.82, 0.24 * (u * TAU).cos(), -0.52).normalize();

    add_ship(&mut s, "raven", raven_pos, 25.0, raven_dir, 0.14 - 0.12 * u, 4.3, 0.62);
    add_ship(&mut s, "caldari", bc_pos, 16.5, bc_dir, -0.20 + 0.15 * u, 4.1, 0.70);
    add_ship(&mut s, "merlin", merlin_pos, 6.5, merlin_dir, -0.46 + 0.30 * (u * PI).sin(), 3.9, 0.88);

    // Dense curved corkscrew Guristas missile salvos (26 active trails across the sky!)
    let amber_plume = Vec3::new(1.42, 0.74, 0.22);
    let frost_plume = Vec3::new(1.12, 0.92, 0.56);
    let shield_cyan = Vec3::new(0.32, 0.94, 1.45);

    for k in 0..12 {
        let kf = k as f32;
        let phase = u * 3.8 + kf / 12.0;
        let lift = Vec3::new(
            0.0,
            18.0 + 14.0 * (kf * 1.37).sin(),
            20.0 * (kf * 2.13).cos(),
        );
        let origin = rattle_pos
            + Vec3::new(6.0, 3.5 * (kf * 0.9).sin(), 5.0 * (kf * 1.4).cos());
        let target = if k % 3 == 0 {
            bc_pos + Vec3::new(-3.0, 2.0 * kf.sin(), 3.0 * kf.cos())
        } else {
            raven_pos + Vec3::new(-5.0, 4.5 * (kf * 1.1).sin(), 4.5 * (kf * 1.7).cos())
        };
        let col = if k % 2 == 0 { amber_plume } else { frost_plume };
        emit_missile_arc(
            &mut s,
            origin,
            target,
            lift,
            3.6 + 1.4 * (kf * 0.7).sin().abs(),
            2.4,
            phase,
            col,
            0.44,
            2.5,
            shield_cyan,
        );
    }

    for k in 0..7 {
        let kf = k as f32;
        let phase = u * 4.4 + kf / 7.0 + 0.18;
        let lift = Vec3::new(0.0, 15.0 + 8.0 * (kf * 1.8).cos(), 16.0 * (kf * 1.3).sin());
        let origin = gila1_pos + Vec3::new(4.0, 1.5, 2.5 * kf.cos());
        let target = bc_pos + Vec3::new(-2.0, 2.5 * kf.sin(), -2.0);
        emit_missile_arc(
            &mut s,
            origin,
            target,
            lift,
            2.8,
            2.8,
            phase,
            amber_plume,
            0.34,
            2.2,
            shield_cyan,
        );
    }

    for k in 0..7 {
        let kf = k as f32;
        let phase = u * 4.2 + kf / 7.0 + 0.42;
        let lift = Vec3::new(0.0, -16.0 - 9.0 * (kf * 1.5).sin(), -18.0 * (kf * 1.1).cos());
        let origin = gila2_pos + Vec3::new(4.0, -1.5, 2.0);
        let target = raven_pos + Vec3::new(-4.0, -3.5, 3.0 * kf.sin());
        emit_missile_arc(
            &mut s,
            origin,
            target,
            lift,
            3.0,
            2.6,
            phase,
            frost_plume,
            0.34,
            2.15,
            shield_cyan,
        );
    }

    // Caldari Navy returning razor-sharp cyan railgun tracers & muzzle flashes
    let rail_cyan = Vec3::new(0.32, 0.96, 1.52);
    let rail_pairs = [
        (raven_pos + raven_dir * 11.0 + Vec3::new(0.0, 2.5, 2.0), rattle_pos + Vec3::new(4.0, 2.0, 2.0)),
        (raven_pos + raven_dir * 11.0 + Vec3::new(0.0, -2.5, -2.0), gila2_pos + Vec3::new(2.0, 1.0, 0.0)),
        (bc_pos + bc_dir * 7.5, gila1_pos + Vec3::new(2.0, -1.0, 1.0)),
        (merlin_pos + merlin_dir * 3.5, gila1_pos + Vec3::new(-1.0, -2.0, 2.0)),
    ];
    for (idx, (from, to)) in rail_pairs.iter().enumerate() {
        for j in 0..3 {
            let ph = (u * 7.6 + idx as f32 * 0.21 + j as f32 * 0.333).fract();
            let ht = (ph * 1.08).min(1.0);
            let tt = (ht - 0.19).max(0.0);
            s.tracer(
                from.lerp(*to, ht),
                from.lerp(*to, tt),
                rail_cyan,
                0.22,
                2.8,
                TracerStyle::Ballistic,
            );
            if ph < 0.14 {
                s.burst(*from, 2.6, rail_cyan, 2.0 * (1.0 - ph / 0.14), ph, BurstStyle::MuzzleFlash);
            } else if ph > 0.88 {
                let imp = (ph - 0.88) / 0.12;
                s.burst(*to, 4.8, rail_cyan, 1.5 * (1.0 - imp), imp, BurstStyle::ShieldHit);
            }
        }
    }

    s.light(rattle_pos + Vec3::new(14.0, 8.0, 10.0), 75.0, Vec3::new(1.85, 0.92, 0.28));
    s.light(raven_pos + Vec3::new(-12.0, 4.0, 10.0), 72.0, Vec3::new(0.35, 1.15, 1.95));
    s
}

/// 36: Retribution — Uedama CONCORD Response
/// Ganker swarm hammering an Obelisk freighter as CONCORD Marshal, Enforcer, and Pacifier warp in.
pub fn retribution(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(118.0, 42.0, 154.0).lerp(Vec3::new(-70.0, 16.0, 148.0), u),
            Vec3::new(4.0, -2.0, 0.0).lerp(Vec3::new(-8.0, 2.0, 4.0), u),
            42.0,
            -0.09 + 0.20 * u,
        ),
        sun: Vec3::new(-0.62, 0.38, 0.68),
        sunlight: Vec3::new(6.8, 7.2, 7.9),
        sun_glare: 0.68,
        disc: 0.024,
        spectral_type: "white",
        ambient: Vec3::new(0.13, 0.21, 0.34),
        bounce: Vec3::new(0.15, 0.24, 0.36),
        fill_axis: Vec3::new(0.45, 0.22, -0.82),
        sky: "c01",
        sky_tint: Vec3::new(0.84, 0.98, 1.20),
        sky_yaw: 0.42 + 0.02 * u,
        stars: 0.85,
        exposure: 1.08,
        bloom: 0.172,
        shadow_center: Vec3::new(0.0, 0.0, 0.0),
        shadow_size: 145.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    // Highsec terrestrial planet horizon below Uedama
    s.planet(
        "terra",
        Vec3::new(-3650.0, -3380.0, -3280.0),
        2720.0,
        Vec3::new(0.18, 2.34 + 0.055 * u, 0.30),
        Some(Vec3::new(0.04, 0.30, 0.68)),
        Some(Vec3::new(0.54, 0.80, 1.00)),
        0.74,
    );

    // Embattled Obelisk freighter lumbering across center
    let obelisk_pos = Vec3::new(-14.0, -4.0, 0.0).lerp(Vec3::new(10.0, -2.0, 4.0), u);
    let obelisk_dir = Vec3::new(24.0, 2.0, 4.0).normalize();
    add_ship(
        &mut s,
        "obelisk",
        obelisk_pos,
        42.0,
        obelisk_dir,
        0.07 + 0.03 * (u * 5.0).sin(),
        3.2,
        0.24,
    );

    // 6x Gankers (2 Thorax, 2 Incursus, 2 Rifter) orbiting tightly around the Obelisk
    let ganker_specs: [(&'static str, f32, f32, f32, f32, f32, bool); 6] = [
        ("thorax", 11.5, 31.0, 0.35, 1.05, 8.0, true),
        ("thorax", 11.0, 34.0, 2.45, 0.95, -9.0, true),
        ("incursus", 5.8, 25.0, 1.25, 1.38, 12.0, true),
        ("incursus", 5.6, 27.0, 4.10, 1.32, -11.0, true),
        ("rifter", 5.8, 29.0, 5.15, 1.45, 5.0, false),
        ("rifter", 5.5, 26.0, 3.20, 1.40, -5.0, false),
    ];

    let mut ganker_positions = [Vec3::ZERO; 6];
    let green_blaster = Vec3::new(0.32, 1.42, 0.42);
    let orange_blaster = Vec3::new(1.48, 0.62, 0.16);

    for (i, &(hull, size, rad, ang0, speed, y_off, is_green)) in ganker_specs.iter().enumerate() {
        let ang = ang0 + u * speed * 2.1;
        let pos = obelisk_pos
            + Vec3::new(
                ang.cos() * rad,
                y_off + 3.5 * (ang * 1.4).sin(),
                ang.sin() * rad * 0.85,
            );
        let tangent = Vec3::new(-ang.sin(), 0.12 * (ang * 1.4).cos(), ang.cos() * 0.85).normalize();
        ganker_positions[i] = pos;
        add_ship(&mut s, hull, pos, size, tangent, -0.42, 3.8, 0.82);

        // Blaster/autocannon hammering the Obelisk hull
        let hit_pt = obelisk_pos
            + Vec3::new(
                (i as f32 - 2.5) * 4.5,
                (y_off * 0.25).clamp(-4.0, 4.0),
                if i % 2 == 0 { 4.8 } else { -4.8 },
            );
        let bolt_col = if is_green { green_blaster } else { orange_blaster };
        let style = if is_green {
            TracerStyle::Plasma
        } else {
            TracerStyle::Ballistic
        };
        for b in 0..3 {
            let ph = (u * 8.2 + i as f32 * 0.19 + b as f32 * 0.333).fract();
            let ht = (ph * 1.12).min(1.0);
            let tt = (ht - 0.22).max(0.0);
            s.tracer(
                pos.lerp(hit_pt, ht),
                pos.lerp(hit_pt, tt),
                bolt_col,
                if is_green { 0.34 } else { 0.22 },
                2.5,
                style,
            );
            if ph > 0.86 {
                let imp = (ph - 0.86) / 0.14;
                s.burst(
                    hit_pt,
                    4.2 + 2.0 * imp,
                    bolt_col,
                    1.55 * (1.0 - imp),
                    imp,
                    if is_green {
                        BurstStyle::ShieldHit
                    } else {
                        BurstStyle::Explosion
                    },
                );
            }
        }
    }

    // CONCORD Response Force (Marshal, Enforcer, Pacifier) — invariant actor order!
    // Smooth high-speed warp deceleration from deep space onto grid across u = 0.04..0.34.
    let warp_in = smoothstep(0.04, 0.34, u);
    let warp_rem = (1.0 - warp_in).powi(3);
    let warp_axis = Vec3::new(-0.76, 0.42, -0.50).normalize();

    let marshal_grid = Vec3::new(-48.0 + 10.0 * u, 20.0 - 4.0 * u, -24.0 + 12.0 * u);
    let enforcer_grid = Vec3::new(-28.0 + 14.0 * u, 30.0 - 6.0 * u, 28.0 - 8.0 * u);
    let pacifier_grid = Vec3::new(-56.0 + 18.0 * u, -10.0 + 8.0 * u, 26.0 - 6.0 * u);

    let marshal_pos = marshal_grid + warp_axis * (440.0 * warp_rem);
    let enforcer_pos = enforcer_grid + warp_axis * (480.0 * warp_rem);
    let pacifier_pos = pacifier_grid + warp_axis * (410.0 * warp_rem);

    let marshal_dir = (ganker_positions[0] - marshal_pos).normalize();
    let enforcer_dir = (ganker_positions[2] - enforcer_pos).normalize();
    let pacifier_dir = (ganker_positions[4] - pacifier_pos).normalize();

    let concord_throttle = 0.38 + 0.62 * (1.0 - warp_in);
    add_ship(&mut s, "marshal", marshal_pos, 22.0, marshal_dir, -0.14 + 0.08 * u, 5.2, concord_throttle);
    add_ship(&mut s, "enforcer", enforcer_pos, 14.0, enforcer_dir, -0.22 + 0.12 * u, 5.0, concord_throttle);
    add_ship(&mut s, "pacifier", pacifier_pos, 7.5, pacifier_dir, 0.24 - 0.18 * u, 4.9, concord_throttle);

    // Warp arrival flash as CONCORD drops out of warp (u ∈ 0.18..0.40)
    let arrival_env = smoothstep(0.16, 0.28, u) * (1.0 - smoothstep(0.30, 0.44, u));
    if arrival_env > 0.01 {
        let warp_col = Vec3::new(0.52, 0.92, 1.55);
        s.burst_with_light(
            marshal_pos,
            24.0 * arrival_env,
            warp_col,
            2.6 * arrival_env,
            u * 2.0,
            BurstStyle::CynoFlare,
            120.0,
            1.1,
        );
        s.burst(
            enforcer_pos,
            16.0 * arrival_env,
            warp_col,
            2.2 * arrival_env,
            u * 2.3 + 0.2,
            BurstStyle::CynoFlare,
        );
        s.burst(
            pacifier_pos,
            12.0 * arrival_env,
            warp_col,
            2.0 * arrival_env,
            u * 2.5 + 0.4,
            BurstStyle::CynoFlare,
        );
    }

    // Signature CONCORD Red/Blue Police Strobe Flashes + local lights
    let strobe_wave = (u * TAU * 14.0).sin();
    let red_strobe = strobe_wave.max(0.0).powf(1.5);
    let blue_strobe = ((-strobe_wave).max(0.0)).powf(1.5);
    let red_col = Vec3::new(2.2, 0.16, 0.14);
    let blue_col = Vec3::new(0.16, 0.56, 2.35);

    let strobe_hosts = [
        (marshal_pos + Vec3::new(0.0, 5.2, 0.0), 4.4),
        (enforcer_pos + Vec3::new(0.0, 3.6, 0.0), 3.2),
        (pacifier_pos + Vec3::new(0.0, 2.2, 0.0), 2.4),
    ];
    for (idx, &(sp, rad)) in strobe_hosts.iter().enumerate() {
        let (c, iv) = if idx % 2 == 0 {
            if red_strobe > blue_strobe {
                (red_col, red_strobe)
            } else {
                (blue_col, blue_strobe)
            }
        } else if blue_strobe > red_strobe {
            (blue_col, blue_strobe)
        } else {
            (red_col, red_strobe)
        };
        s.burst(sp, rad, c, 2.1 * (0.25 + 0.75 * iv), u * 8.0 + idx as f32 * 0.3, BurstStyle::MuzzleFlash);
    }
    s.light(marshal_pos + Vec3::new(0.0, 7.0, 0.0), 68.0, red_col * (0.3 + 1.4 * red_strobe));
    s.light(enforcer_pos + Vec3::new(0.0, 6.0, 0.0), 64.0, blue_col * (0.3 + 1.4 * blue_strobe));

    // Precision white-blue CONCORD Laser execution beams once on grid (u > 0.28)
    let engage = smoothstep(0.26, 0.36, u);
    if engage > 0.01 {
        let concord_beam = Vec3::new(0.74, 0.96, 1.55);
        let pairings = [
            (marshal_pos + marshal_dir * 10.0, ganker_positions[0], 0.32, 0.10),
            (marshal_pos + marshal_dir * 10.0 + Vec3::new(0.0, -2.0, 0.0), ganker_positions[1], 0.26, 0.42),
            (enforcer_pos + enforcer_dir * 6.5, ganker_positions[2], 0.22, 0.25),
            (enforcer_pos + enforcer_dir * 6.5, ganker_positions[3], 0.19, 0.68),
            (pacifier_pos + pacifier_dir * 3.8, ganker_positions[4], 0.16, 0.51),
            (pacifier_pos + pacifier_dir * 3.8, ganker_positions[5], 0.15, 0.84),
        ];
        for (k, &(orig, dst, width, ph)) in pairings.iter().enumerate() {
            let p = engage * (0.45 + 0.55 * cycle_pulse(u * 6.5 + ph, 0.78));
            s.beam(orig, dst, concord_beam, 2.2 * p, width, 1.85, ph, BeamStyle::Laser);
            s.burst(
                dst,
                5.4 + 2.4 * p,
                concord_beam,
                1.8 * p,
                (u * 5.0 + ph).fract(),
                BurstStyle::ShieldHit,
            );
            // Escalating ganker hull explosions under CONCORD punishment
            let boom = cycle_pulse(u * 4.2 + k as f32 * 0.17, 0.42) * smoothstep(0.45, 0.78, u);
            if boom > 0.05 {
                s.burst(
                    dst + Vec3::new(0.0, 1.0, 0.0),
                    7.8 * boom,
                    Vec3::new(1.55, 0.72, 0.22),
                    2.6 * boom,
                    (u * 3.2 + ph).fract(),
                    BurstStyle::Explosion,
                );
            }
        }
    }

    s.light(obelisk_pos + Vec3::new(0.0, 12.0, 18.0), 58.0, Vec3::new(0.85, 1.05, 0.72));
    s
}

/// 37: Broadside — Syndicate Serpentis vs Mordu's Legion
/// Steep-banking Serpentis Vindicator & Vigilant charging with blasters and emerald webs vs kiting Mordu fleet.
pub fn broadside(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(86.0, 56.0, 152.0).lerp(Vec3::new(-72.0, -16.0, 146.0), u),
            Vec3::new(2.0, 3.0, 0.0).lerp(Vec3::new(-4.0, 1.0, 2.0), u),
            40.0,
            0.15 - 0.28 * u,
        ),
        sun: Vec3::new(-0.68, 0.32, 0.22),
        sunlight: Vec3::new(5.4, 5.8, 6.6),
        sun_glare: 0.56,
        disc: 0.020,
        spectral_type: "blue",
        ambient: Vec3::new(0.09, 0.14, 0.20),
        bounce: Vec3::new(0.10, 0.20, 0.28),
        fill_axis: Vec3::new(0.62, -0.34, 0.68),
        sky: "j01",
        sky_tint: Vec3::new(0.96, 1.12, 1.28),
        sky_yaw: 0.14 + 0.03 * u,
        stars: 1.78,
        exposure: 1.09,
        bloom: 0.175,
        shadow_center: Vec3::new(0.0, 2.0, 0.0),
        shadow_size: 145.0,
        seconds: u * 41.0,
        ..Default::default()
    };

    // Serpentis brawlers charging hard at steep bank angles
    let vindi_pos = Vec3::new(-64.0, 14.0, -18.0).lerp(Vec3::new(-10.0, -4.0, 18.0), u);
    let vindi_dir = Vec3::new(54.0, -18.0, 36.0).normalize();

    let vigi_pos = Vec3::new(-46.0, -16.0, 12.0).lerp(Vec3::new(10.0, -18.0, 28.0), u);
    let vigi_dir = Vec3::new(56.0, -2.0, 16.0).normalize();

    add_ship(&mut s, "vindicator", vindi_pos, 28.0, vindi_dir, -0.46 + 0.10 * u, 4.4, 0.84);
    add_ship(&mut s, "vigilant", vigi_pos, 15.5, vigi_dir, -0.54 + 0.14 * u, 4.3, 0.90);

    // Mordu's Legion razor-flat kiters peeling gracefully across the starboard side
    let barghest_pos = Vec3::new(40.0, 10.0, -24.0).lerp(Vec3::new(74.0, 14.0, 12.0), u);
    let barghest_dir = Vec3::new(34.0, 4.0, 36.0).normalize();

    let orthrus_pos = Vec3::new(26.0, 24.0, 14.0).lerp(Vec3::new(62.0, 26.0, -12.0), u);
    let orthrus_dir = Vec3::new(36.0, 2.0, -26.0).normalize();

    let garmur_pos = Vec3::new(18.0, -6.0, 36.0).lerp(Vec3::new(56.0, 8.0, 34.0), u)
        + Vec3::new(0.0, 5.0 * (u * PI).sin(), 0.0);
    let garmur_dir = Vec3::new(38.0, 14.0, -2.0).normalize();

    add_ship(&mut s, "barghest", barghest_pos, 29.0, barghest_dir, 0.05, 4.6, 0.72);
    add_ship(&mut s, "orthrus", orthrus_pos, 16.0, orthrus_dir, 0.07, 4.4, 0.86);
    add_ship(&mut s, "garmur", garmur_pos, 7.2, garmur_dir, 0.12, 4.2, 0.94);

    // Signature Serpentis Emerald Stasis Webifier Tethers (BeamStyle::Mining)
    let web_emerald = Vec3::new(0.18, 1.42, 0.56);
    let web_pulse1 = 0.72 + 0.28 * (u * TAU * 3.0).sin();
    let web_pulse2 = 0.72 + 0.28 * (u * TAU * 3.0 + 1.9).sin();
    s.beam(
        vindi_pos + Vec3::new(6.0, 3.0, 2.0),
        barghest_pos + Vec3::new(-4.0, -1.0, 1.0),
        web_emerald,
        1.55 * web_pulse1,
        0.26,
        0.95,
        0.14,
        BeamStyle::Mining,
    );
    s.beam(
        vindi_pos + Vec3::new(5.0, 4.5, -1.0),
        orthrus_pos + Vec3::new(-2.0, -1.5, 0.0),
        web_emerald,
        1.35 * web_pulse2,
        0.22,
        1.05,
        0.48,
        BeamStyle::Mining,
    );
    s.beam(
        vigi_pos + Vec3::new(4.0, 1.5, 1.0),
        garmur_pos,
        Vec3::new(0.24, 1.48, 0.68),
        1.25 * web_pulse1,
        0.18,
        1.15,
        0.79,
        BeamStyle::Mining,
    );

    // Blazing Serpentis Green Plasma Blaster Streams
    let plasma_green = Vec3::new(0.34, 1.55, 0.42);
    let blaster_runs = [
        (vindi_pos + vindi_dir * 12.0 + Vec3::new(0.0, 2.5, 2.0), barghest_pos + Vec3::new(-5.0, 1.0, 2.0)),
        (vindi_pos + vindi_dir * 12.0 + Vec3::new(0.0, -2.0, -2.0), barghest_pos + Vec3::new(-3.0, -2.0, -2.0)),
        (vindi_pos + vindi_dir * 10.0 + Vec3::new(2.0, 3.0, 0.0), orthrus_pos),
        (vigi_pos + vigi_dir * 7.0, orthrus_pos + Vec3::new(-1.0, -2.0, 1.0)),
        (vigi_pos + vigi_dir * 7.0 + Vec3::new(0.0, -1.5, 1.5), garmur_pos),
    ];
    for (idx, &(from, to)) in blaster_runs.iter().enumerate() {
        for j in 0..4 {
            let ph = (u * 7.4 + idx as f32 * 0.18 + j as f32 * 0.25).fract();
            let ht = (ph * 1.10).min(1.0);
            let tt = (ht - 0.14).max(0.0);
            s.tracer(
                from.lerp(to, ht),
                from.lerp(to, tt),
                plasma_green,
                0.38,
                2.6,
                TracerStyle::Plasma,
            );
            if ph < 0.12 {
                s.burst(from, 2.8, plasma_green, 2.0 * (1.0 - ph / 0.12), ph, BurstStyle::MuzzleFlash);
            } else if ph > 0.88 {
                let imp = (ph - 0.88) / 0.12;
                s.burst(to, 5.2, plasma_green, 1.65 * (1.0 - imp), imp, BurstStyle::ShieldHit);
            }
        }
    }

    // Mordu's Legion Long Cyan Missile Arcs curving back onto the Serpentis chargers
    let mordu_cyan = Vec3::new(0.28, 0.98, 1.52);
    let mordu_ice = Vec3::new(0.62, 1.18, 1.55);
    for k in 0..10 {
        let kf = k as f32;
        let phase = u * 3.6 + kf / 10.0;
        let lift = Vec3::new(
            0.0,
            16.0 * (kf * 1.1).cos() + 6.0,
            22.0 * (kf * 1.7).sin(),
        );
        let origin = barghest_pos + Vec3::new(-4.0, 1.5 * kf.sin(), 4.5 * (kf * 0.8).cos());
        let target = if k % 3 == 0 {
            vigi_pos + Vec3::new(2.0, 1.5, 0.0)
        } else {
            vindi_pos + Vec3::new(4.0, 3.0 * kf.sin(), 2.5 * kf.cos())
        };
        emit_missile_arc(
            &mut s,
            origin,
            target,
            lift,
            2.4,
            1.8,
            phase,
            if k % 2 == 0 { mordu_cyan } else { mordu_ice },
            0.42,
            2.45,
            mordu_cyan,
        );
    }
    for k in 0..6 {
        let kf = k as f32;
        let phase = u * 4.2 + kf / 6.0 + 0.25;
        let origin = if k % 2 == 0 { orthrus_pos } else { garmur_pos };
        let target = if k % 2 == 0 { vindi_pos } else { vigi_pos };
        let lift = Vec3::new(0.0, 14.0 - 24.0 * (k % 2) as f32, 14.0 * kf.cos());
        emit_missile_arc(
            &mut s,
            origin,
            target,
            lift,
            2.0,
            2.1,
            phase,
            mordu_cyan,
            0.32,
            2.2,
            mordu_ice,
        );
    }

    s.light(vindi_pos + Vec3::new(10.0, 6.0, 10.0), 74.0, Vec3::new(0.24, 1.65, 0.52));
    s.light(barghest_pos + Vec3::new(-12.0, 6.0, 12.0), 76.0, Vec3::new(0.26, 1.05, 1.75));
    s
}
