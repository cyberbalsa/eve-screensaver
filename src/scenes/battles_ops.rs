use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::traffic::{Lane, PortTraffic};
use crate::scenes::{
    Actor, Beam, BeamStyle, BurstStyle, Scene, TracerStyle, Viewpoint, euler_yxz,
};

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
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

/// 38: Cynosural — Nullsec Titan Bridge
/// Recon Moa igniting a towering cynosural beacon as an Erebus Titan and Gallente capitals jump in.
pub fn cynosural(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-156.0, -30.0, 206.0).lerp(Vec3::new(98.0, 44.0, 214.0), u),
            Vec3::new(2.0, 6.0, -8.0).lerp(Vec3::new(10.0, 4.0, 4.0), u),
            42.0,
            -0.12 + 0.22 * u,
        ),
        sun: Vec3::new(0.54, 0.36, -0.76),
        sunlight: Vec3::new(3.2, 4.5, 6.8),
        sun_glare: 0.48,
        disc: 0.022,
        spectral_type: "blue",
        ambient: Vec3::new(0.08, 0.14, 0.24),
        bounce: Vec3::new(0.12, 0.24, 0.42),
        fill_axis: Vec3::new(-0.62, -0.18, 0.76),
        sky: "c04",
        sky_tint: Vec3::new(0.68, 0.86, 1.18),
        sky_yaw: 0.26 + 0.02 * u,
        sky_lift: Vec3::new(0.002, 0.006, 0.012),
        stars: 1.48,
        exposure: 1.06,
        bloom: 0.185,
        shadow_center: Vec3::new(10.0, 4.0, -8.0),
        shadow_size: 180.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    // Recon Moa lighting the Cynosural Field in foreground-left
    let moa_pos = Vec3::new(-44.0, -16.0, 46.0);
    let moa_dir = Vec3::new(0.76, 0.18, -0.62).normalize();
    add_ship(&mut s, "moa", moa_pos, 11.5, moa_dir, 0.08, 4.4, 0.10);

    // Towering Cyan-White Cynosural WarpPillar + CynoFlare Lighthouse
    let cyno_core = moa_pos + Vec3::new(0.0, 5.0, 0.0);
    let cyno_col = Vec3::new(0.42, 0.96, 1.52);
    let cyno_pulse = 0.88 + 0.14 * (u * TAU * 4.0).sin();

    s.beam(
        cyno_core + Vec3::new(0.0, -155.0, 0.0),
        cyno_core + Vec3::new(0.0, 185.0, 0.0),
        cyno_col,
        2.15 * cyno_pulse,
        3.6,
        0.82,
        0.10,
        BeamStyle::WarpPillar,
    );
    s.beam(
        cyno_core + Vec3::new(0.0, -130.0, 0.0),
        cyno_core + Vec3::new(0.0, 160.0, 0.0),
        Vec3::new(0.84, 0.98, 1.25),
        2.55 * cyno_pulse,
        1.15,
        1.25,
        0.48,
        BeamStyle::WarpPillar,
    );
    s.burst_with_light(
        cyno_core,
        26.0 * cyno_pulse,
        cyno_col,
        2.65,
        u * 1.4,
        BurstStyle::CynoFlare,
        210.0,
        1.35,
    );
    s.burst(
        cyno_core,
        19.0,
        Vec3::new(0.68, 1.05, 1.50),
        1.45,
        (u * 2.8).fract(),
        BurstStyle::ShieldHit,
    );

    // Colossal Gallente Capital Drop gliding out of radiant jump-arrival waves
    let ease_out = |t: f32| -> f32 {
        let k = t.clamp(0.0, 1.0);
        1.0 - (1.0 - k).powi(3)
    };
    let fleet_dir = Vec3::new(0.44, -0.05, 0.90).normalize();

    let erebus_arr = ease_out((u + 0.14) / 1.14);
    let erebus_origin = Vec3::new(-18.0, 10.0, -68.0);
    let erebus_pos = erebus_origin.lerp(Vec3::new(20.0, 6.0, 4.0), erebus_arr);

    let moros_arr = ease_out((u - 0.02) / 0.98);
    let moros_origin = Vec3::new(42.0, -24.0, -62.0);
    let moros_pos = moros_origin.lerp(Vec3::new(68.0, -18.0, 12.0), moros_arr);

    let domi_arr = ease_out((u - 0.08) / 0.92);
    let domi_origin = Vec3::new(56.0, 30.0, -64.0);
    let domi_pos = domi_origin.lerp(Vec3::new(80.0, 22.0, 14.0), domi_arr);

    let mega_arr = ease_out((u - 0.05) / 0.95);
    let mega_origin = Vec3::new(-24.0, -28.0, -78.0);
    let mega_pos = mega_origin.lerp(Vec3::new(4.0, -22.0, -12.0), mega_arr);

    add_ship(&mut s, "erebus", erebus_pos, 86.0, fleet_dir, -0.08 + 0.06 * u, 4.6, 0.42 + 0.35 * (1.0 - erebus_arr));
    add_ship(&mut s, "moros", moros_pos, 34.0, fleet_dir, 0.10 - 0.06 * u, 4.4, 0.50 + 0.35 * (1.0 - moros_arr));
    add_ship(&mut s, "dominix", domi_pos, 21.0, fleet_dir, -0.14 + 0.08 * u, 4.2, 0.55 + 0.35 * (1.0 - domi_arr));
    add_ship(&mut s, "megathron", mega_pos, 22.0, fleet_dir, 0.16 - 0.08 * u, 4.3, 0.55 + 0.35 * (1.0 - mega_arr));

    // Jump-arrival CynoFlare & expanding ShieldHit shockwaves at each capital entry aperture
    let portals = [
        (erebus_origin + fleet_dir * 12.0, 38.0, 0.00, 1.35),
        (moros_origin + fleet_dir * 8.0, 22.0, 0.16, 1.15),
        (domi_origin + fleet_dir * 8.0, 18.0, 0.28, 1.05),
        (mega_origin + fleet_dir * 8.0, 18.0, 0.22, 1.05),
    ];
    for (i, &(pos, rad, t0, boost)) in portals.iter().enumerate() {
        let wave = (0.42 + 0.58 * (1.0 - smoothstep(t0, t0 + 0.55, u)))
            * (0.85 + 0.15 * (u * TAU * 2.5 + i as f32 * 1.1).sin());
        s.burst(
            pos,
            rad * (0.85 + 0.30 * wave),
            Vec3::new(0.46, 0.98, 1.55),
            2.15 * wave * boost,
            (u * 1.8 + i as f32 * 0.23).fract(),
            BurstStyle::CynoFlare,
        );
        s.burst(
            pos + fleet_dir * 6.0,
            rad * 1.15,
            Vec3::new(0.36, 0.90, 1.48),
            1.55 * wave,
            (u * 2.6 + i as f32 * 0.31).fract(),
            BurstStyle::ShieldHit,
        );
    }

    // Crisp blue-white capital hull lighting from the cyno & jump flash
    s.light(erebus_pos + Vec3::new(-38.0, 12.0, 28.0), 150.0, Vec3::new(0.48, 1.25, 2.25));
    s.light(moros_pos + Vec3::new(-20.0, 10.0, 18.0), 95.0, Vec3::new(0.38, 1.05, 1.85));
    s.light(erebus_origin + Vec3::new(0.0, 18.0, 12.0), 140.0, Vec3::new(0.55, 1.22, 2.15));
    s
}

/// 39: Moon Fracture — Metropolis Rorqual Belt
/// Monumental Rorqual, Orca, Hulks, Ventures, and drones strip-mining a rich asteroid belt over a moon.
pub fn moon_fracture(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-144.0, 48.0, 166.0).lerp(Vec3::new(90.0, 22.0, 152.0), u),
            Vec3::new(-4.0, -2.0, -4.0).lerp(Vec3::new(8.0, -4.0, 4.0), u),
            41.0,
            0.08 - 0.16 * u,
        ),
        sun: Vec3::new(0.76, 0.42, -0.48),
        sunlight: Vec3::new(7.4, 5.2, 3.1),
        sun_glare: 0.72,
        disc: 0.036,
        spectral_type: "amber",
        ambient: Vec3::new(0.18, 0.17, 0.19),
        bounce: Vec3::new(0.24, 0.21, 0.18),
        fill_axis: Vec3::new(-0.56, -0.24, 0.80),
        sky: "m03",
        sky_tint: Vec3::new(1.06, 0.88, 0.72),
        sky_yaw: 0.38 + 0.03 * u,
        sky_lift: Vec3::new(0.008, 0.005, 0.003),
        stars: 1.05,
        exposure: 1.08,
        bloom: 0.155,
        mist: Vec3::new(0.036, 0.028, 0.022),
        density: 0.00048,
        shadow_center: Vec3::new(4.0, -4.0, 0.0),
        shadow_size: 165.0,
        seconds: u * 44.0,
        ..Default::default()
    };

    // Fractured Selene moon looming close behind the belt
    s.planet(
        "selene",
        Vec3::new(-1480.0, -2140.0, -2640.0),
        1860.0,
        Vec3::new(0.24, 1.38 + u * 0.045, -0.18),
        None,
        Some(Vec3::new(0.88, 0.78, 0.68)),
        1.02,
    );

    // Rich asteroid arc: rock_l, rock_m, crystal_l slowly tumbling
    let rocks: [(&'static str, Vec3, f32, Vec3, f32); 9] = [
        ("rock_l", Vec3::new(34.0, -6.0, -14.0), 25.0, Vec3::new(0.3, 0.6, 0.2), 0.12),
        ("crystal_l", Vec3::new(16.0, 8.0, 12.0), 17.5, Vec3::new(-0.2, 1.1, 0.4), -0.15),
        ("rock_l", Vec3::new(56.0, 14.0, 22.0), 22.0, Vec3::new(0.4, -0.8, 0.1), 0.10),
        ("crystal_l", Vec3::new(42.0, -24.0, 18.0), 16.0, Vec3::new(0.1, 2.2, -0.3), 0.18),
        ("rock_m", Vec3::new(4.0, -26.0, -18.0), 14.5, Vec3::new(-0.4, 0.4, 0.6), -0.20),
        ("rock_m", Vec3::new(66.0, -10.0, -26.0), 15.0, Vec3::new(0.2, -1.4, 0.3), 0.16),
        ("crystal_l", Vec3::new(-6.0, 22.0, -24.0), 14.0, Vec3::new(0.5, 0.9, -0.2), -0.14),
        ("rock_l", Vec3::new(82.0, -20.0, -4.0), 24.0, Vec3::new(-0.1, 1.7, 0.5), 0.09),
        ("rock_m", Vec3::new(28.0, 26.0, -34.0), 13.0, Vec3::new(0.3, -0.5, -0.4), 0.19),
    ];
    for &(mesh, pos, size, base_rot, spin) in &rocks {
        s.add(
            mesh,
            pos,
            size,
            base_rot + Vec3::new(spin * 0.4 * u, spin * u, spin * 0.25 * u),
            1.4,
        );
    }

    // Monumental Rorqual & Orca industrial command anchors
    let rorq_pos = Vec3::new(-58.0 + 6.0 * u, 13.0 + 1.5 * (u * PI).sin(), -14.0);
    let rorq_dir = (rocks[0].1 - rorq_pos).normalize();
    add_ship(&mut s, "rorqual", rorq_pos, 46.0, rorq_dir, -0.06, 4.4, 0.18);

    let orca_pos = Vec3::new(-32.0 + 5.0 * u, -16.0 + 1.2 * (u * PI + 1.0).sin(), 24.0);
    let orca_dir = (rocks[3].1 - orca_pos).normalize();
    add_ship(&mut s, "orca", orca_pos, 26.0, orca_dir, 0.05, 3.8, 0.22);

    // 3x Hulk mining exhumers + 2x Venture frigates
    let hulks = [
        (Vec3::new(-8.0 + 4.0 * u, 6.0 + 2.0 * (u * TAU).sin(), 30.0 - 4.0 * u), rocks[1].1, 11.5),
        (Vec3::new(10.0 - 3.0 * u, -12.0 + 1.8 * (u * TAU + 1.4).sin(), 36.0 - 5.0 * u), rocks[3].1, 11.0),
        (Vec3::new(2.0 + 5.0 * u, 18.0 + 1.6 * (u * TAU + 2.6).sin(), -6.0 + 3.0 * u), rocks[0].1, 10.8),
    ];
    for (i, &(pos, rock_pos, size)) in hulks.iter().enumerate() {
        let dir = (rock_pos - pos).normalize();
        add_ship(&mut s, "hulk", pos, size, dir, 0.08 * (u * 3.0 + i as f32).sin(), 3.6, 0.25);
    }

    let ventures = [
        (Vec3::new(-22.0 + 8.0 * u, 26.0 - 3.0 * u, -6.0 + 4.0 * u), rocks[6].1, 6.2),
        (Vec3::new(26.0 - 4.0 * u, -24.0 + 3.0 * (u * PI).sin(), -4.0 + 6.0 * u), rocks[4].1, 5.8),
    ];
    for (i, &(pos, rock_pos, size)) in ventures.iter().enumerate() {
        let dir = (rock_pos - pos).normalize();
        add_ship(&mut s, "venture", pos, size, dir, -0.14 + 0.18 * (u * 4.0 + i as f32).sin(), 3.4, 0.36);
    }

    // 4x ORE Excavator / Welder drones working the main crystal & rock faces
    let drone_targets = [rocks[1].1, rocks[0].1, rocks[3].1, rocks[2].1];
    let mut drone_positions = [Vec3::ZERO; 4];
    for (k, &rt) in drone_targets.iter().enumerate() {
        let kf = k as f32;
        let ang = u * TAU * 0.75 + kf * 1.55;
        let orbit = Vec3::new(ang.cos() * 14.0, 5.5 * (ang * 1.4).sin(), ang.sin() * 14.0);
        let dpos = rt + orbit;
        let ddir = (rt - dpos).normalize();
        drone_positions[k] = dpos;
        add_ship(&mut s, "welder", dpos, 2.5, ddir, 0.22 * (u * 5.0 + kf).sin(), 3.2, 0.42);
    }

    // 10+ steady shimmering emerald-cyan Mining lasers + warm golden ore sparks at impact points
    let emerald_a = Vec3::new(0.18, 1.32, 0.94);
    let emerald_b = Vec3::new(0.28, 1.42, 0.72);
    let ore_spark = Vec3::new(1.52, 0.92, 0.28);

    let mining_links: [(Vec3, Vec3, f32, Vec3, f32); 12] = [
        // Rorqual heavy mining/tractor beams
        (rorq_pos + rorq_dir * 18.0 + Vec3::new(0.0, 3.0, 2.0), rocks[0].1 + Vec3::new(-9.0, 3.0, 4.0), 0.34, emerald_a, 0.05),
        (rorq_pos + rorq_dir * 16.0 + Vec3::new(0.0, -3.0, -2.0), rocks[1].1 + Vec3::new(-6.0, 1.0, -3.0), 0.30, emerald_b, 0.22),
        // Orca support beams
        (orca_pos + orca_dir * 10.0 + Vec3::new(0.0, 2.0, 0.0), rocks[3].1 + Vec3::new(-6.0, 2.0, 3.0), 0.26, emerald_a, 0.37),
        // Hulk #1 twin strip miners
        (hulks[0].0 + Vec3::new(2.0, 1.2, -1.5), rocks[1].1 + Vec3::new(-4.0, 2.5, 5.0), 0.22, emerald_b, 0.14),
        (hulks[0].0 + Vec3::new(2.0, -1.2, -1.5), rocks[1].1 + Vec3::new(-3.0, -2.5, 5.5), 0.22, emerald_a, 0.49),
        // Hulk #2 twin strip miners
        (hulks[1].0 + Vec3::new(2.0, 1.0, -1.5), rocks[3].1 + Vec3::new(-5.0, 1.5, 4.5), 0.22, emerald_a, 0.61),
        (hulks[1].0 + Vec3::new(2.0, -1.0, -1.5), rocks[3].1 + Vec3::new(-4.0, -3.0, 3.5), 0.22, emerald_b, 0.77),
        // Hulk #3 twin strip miners
        (hulks[2].0 + Vec3::new(2.5, 1.0, -1.0), rocks[0].1 + Vec3::new(-8.0, 5.5, 5.0), 0.22, emerald_b, 0.31),
        (hulks[2].0 + Vec3::new(2.5, -1.0, -1.0), rocks[2].1 + Vec3::new(-7.0, 1.0, -3.0), 0.22, emerald_a, 0.88),
        // Ventures
        (ventures[0].0 + Vec3::new(1.5, 0.0, -1.5), rocks[6].1 + Vec3::new(-3.0, -1.5, 4.0), 0.16, emerald_a, 0.43),
        (ventures[1].0 + Vec3::new(-1.5, 0.0, -1.5), rocks[4].1 + Vec3::new(4.5, 1.0, 3.5), 0.16, emerald_b, 0.69),
        // Drone #0 bonus strip link
        (drone_positions[0], rocks[1].1 + Vec3::new(3.0, 2.0, 3.0), 0.14, emerald_b, 0.92),
    ];

    for (idx, &(orig, contact, width, col, ph)) in mining_links.iter().enumerate() {
        let shimmer = 0.80 + 0.22 * (u * TAU * 4.5 + ph * TAU).sin();
        s.beam(orig, contact, col, 1.55 * shimmer, width, 0.95, ph, BeamStyle::Mining);
        let spark_env = 0.65 + 0.35 * (u * TAU * 7.0 + idx as f32 * 0.9).sin();
        s.burst(
            contact,
            3.2 + 1.2 * spark_env,
            ore_spark,
            1.45 * spark_env,
            (u * 3.5 + ph).fract(),
            BurstStyle::MuzzleFlash,
        );
    }

    // Remaining 3 drones firing crisp ORE beams onto their rocks
    for k in 1..4 {
        let dpos = drone_positions[k];
        let to = drone_targets[k];
        let dir = (to - dpos).normalize();
        let hit = to - dir * 7.5;
        s.beams.push(Beam::repair(dpos + dir * 1.3, hit, 0.95, k as f32 * 0.27));
        s.burst(hit, 2.4, ore_spark, 1.2, (u * 4.2 + k as f32 * 0.3).fract(), BurstStyle::MuzzleFlash);
    }

    // Warm golden ore glow & emerald industrial illumination
    s.light(rocks[1].1 + Vec3::new(-6.0, 4.0, 12.0), 58.0, Vec3::new(0.45, 1.55, 1.12));
    s.light(rocks[0].1 + Vec3::new(-14.0, 6.0, 10.0), 66.0, Vec3::new(1.55, 1.05, 0.42));
    s.light(rorq_pos + Vec3::new(22.0, 6.0, 18.0), 75.0, Vec3::new(1.35, 0.88, 0.38));
    s
}

/// 40: Stargate Transit — The Forge Jump Gate
/// Caldari Stargate with glowing azure event horizon, periodic jump flashes, and two-way traffic streams.
pub fn stargate_transit(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(138.0, 44.0, 180.0).lerp(Vec3::new(-96.0, 18.0, 190.0), u),
            Vec3::new(0.0, 2.0, 0.0),
            42.0,
            -0.10 + 0.18 * u,
        ),
        sun: Vec3::new(-0.56, 0.42, 0.72),
        sunlight: Vec3::new(6.8, 7.6, 8.9),
        sun_glare: 0.70,
        disc: 0.025,
        spectral_type: "white",
        ambient: Vec3::new(0.12, 0.22, 0.36),
        bounce: Vec3::new(0.16, 0.28, 0.44),
        fill_axis: Vec3::new(0.42, 0.18, -0.86),
        sky: "c01",
        sky_tint: Vec3::new(0.84, 0.98, 1.22),
        sky_yaw: 0.36 + 0.02 * u,
        stars: 0.92,
        exposure: 1.07,
        bloom: 0.168,
        shadow_center: Vec3::ZERO,
        shadow_size: 160.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Caldari Stargate centered at origin
    let gate_rot = Vec3::new(0.05, 0.34, -0.04);
    let gate_mat = euler_yxz(gate_rot);
    let gate_axis = gate_mat.transform_vector3(Vec3::Z).normalize();
    s.add("gate_caldari", Vec3::ZERO, 92.0, gate_rot, 4.8);

    // Glowing Azure Event Horizon + Periodic Blue-White Jump Flashes
    let azure = Vec3::new(0.28, 0.80, 1.52);
    let jump_wave = (u * PI * 4.0).sin().abs().powi(6);
    let core_pulse = 0.88 + 0.14 * (u * TAU * 3.0).sin() + 0.75 * jump_wave;

    s.burst_with_light(
        Vec3::ZERO,
        25.0 + 12.0 * jump_wave,
        azure,
        1.85 * core_pulse,
        u * 1.3,
        BurstStyle::CynoFlare,
        150.0,
        1.05,
    );
    s.burst(
        Vec3::ZERO,
        14.0 + 8.0 * jump_wave,
        Vec3::new(0.75, 0.96, 1.40),
        1.95 + 1.45 * jump_wave,
        (u * 2.2).fract(),
        BurstStyle::CynoFlare,
    );
    s.burst(
        Vec3::ZERO,
        22.0 + 16.0 * jump_wave,
        Vec3::new(0.45, 0.92, 1.55),
        0.95 + 1.65 * jump_wave,
        (u * 4.0).fract(),
        BurstStyle::ShieldHit,
    );
    s.beam(
        -gate_axis * 42.0,
        gate_axis * 42.0,
        azure,
        0.95 + 1.35 * jump_wave,
        2.4 + 1.2 * jump_wave,
        1.1,
        0.2,
        BeamStyle::WarpPillar,
    );

    // Hero freighter decelerating smoothly into the gate & battlecruiser emerging out the opposite side
    let decel = 1.0 - (1.0 - u).powf(1.8);
    let freighter_pos = gate_mat.transform_point3(Vec3::new(14.0 - 12.0 * decel, -8.0 + 7.0 * decel, 118.0 - 94.0 * decel));
    let freighter_dir = (Vec3::ZERO - freighter_pos).normalize();
    add_ship(&mut s, "charon", freighter_pos, 18.0, freighter_dir, -0.05, 3.6, 0.18 + 0.35 * (1.0 - decel));

    let emerge_pos = gate_mat.transform_point3(Vec3::new(-16.0 - 24.0 * u, 6.0 + 10.0 * u, -26.0 - 98.0 * u));
    let emerge_dir = gate_mat.transform_vector3(Vec3::new(-0.24, 0.10, -0.96)).normalize();
    add_ship(&mut s, "caldari", emerge_pos, 12.5, emerge_dir, 0.12 - 0.08 * u, 4.1, 0.76);

    // Two-way PortTraffic streams decelerating into and accelerating out of the stargate
    let mut port = PortTraffic::new(&mut s, gate_mat, u * 42.0 + 7.0);
    // Inbound cargo/freighter convoy decelerating into the front aperture
    port.line(
        Lane::new(
            Vec3::new(6.0, 2.0, 22.0),
            Vec3::new(12.0, 6.0, 74.0),
            Vec3::new(68.0, 18.0, 138.0),
            Vec3::new(235.0, 48.0, 210.0),
        ),
        true,
        54.0,
        8.0,
        5,
        true,
        true,
        false,
    );
    // Outbound battleships/cruisers accelerating out of the front aperture
    port.line(
        Lane::new(
            Vec3::new(-8.0, -3.0, 20.0),
            Vec3::new(-18.0, -8.0, 68.0),
            Vec3::new(-82.0, -24.0, 124.0),
            Vec3::new(-240.0, -54.0, 195.0),
        ),
        false,
        42.0,
        14.0,
        6,
        false,
        false,
        false,
    );
    // Reverse-side inbound stream
    port.line(
        Lane::new(
            Vec3::new(-6.0, 4.0, -22.0),
            Vec3::new(-24.0, 12.0, -78.0),
            Vec3::new(-94.0, 28.0, -142.0),
            Vec3::new(-245.0, 56.0, -215.0),
        ),
        true,
        48.0,
        19.0,
        5,
        false,
        false,
        false,
    );
    // Reverse-side outbound cargo stream
    port.line(
        Lane::new(
            Vec3::new(9.0, -4.0, -22.0),
            Vec3::new(26.0, -14.0, -82.0),
            Vec3::new(92.0, -28.0, -146.0),
            Vec3::new(240.0, -44.0, -220.0),
        ),
        false,
        58.0,
        3.0,
        5,
        true,
        false,
        false,
    );
    // Caldari Navy gate security patrol sweeping overhead
    port.patrol(
        Vec3::new(-215.0, 58.0, 92.0),
        Vec3::new(215.0, 42.0, 96.0),
        Vec3::new(0.0, -18.0, -28.0),
        52.0,
        11.0,
    );

    s.light(gate_mat.transform_point3(Vec3::new(0.0, 24.0, 34.0)), 62.0, Vec3::new(0.24, 0.85, 1.65));
    s.light(gate_mat.transform_point3(Vec3::new(0.0, -24.0, -34.0)), 62.0, Vec3::new(0.24, 0.85, 1.65));
    s
}

/// 41: Fortizar Foundry — Perimeter Upwell Citadel
/// Massive Upwell Fortizar + distant Tatara with dense convoys, welder repair arcs, and a docked Chimera.
pub fn fortizar_foundry(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-166.0, 56.0, 214.0).lerp(Vec3::new(118.0, 18.0, 224.0), u),
            Vec3::new(-6.0, 4.0, 0.0).lerp(Vec3::new(14.0, -4.0, 4.0), u),
            41.0,
            0.09 - 0.17 * u,
        ),
        sun: Vec3::new(-0.74, 0.42, 0.52),
        sunlight: Vec3::new(4.4, 5.1, 6.2),
        sun_glare: 0.56,
        disc: 0.022,
        spectral_type: "white",
        ambient: Vec3::new(0.21, 0.31, 0.44),
        bounce: Vec3::new(0.19, 0.30, 0.43),
        fill_axis: Vec3::new(0.58, -0.14, 0.80),
        sky: "c02",
        sky_tint: Vec3::new(0.90, 0.96, 1.06),
        sky_yaw: 0.24 + 0.02 * u,
        sky_lift: Vec3::new(0.010, 0.014, 0.020),
        stars: 0.68,
        exposure: 1.05,
        bloom: 0.138,
        mist: Vec3::new(0.020, 0.028, 0.038),
        density: 0.00058,
        shadow_center: Vec3::new(6.0, -2.0, 8.0),
        shadow_size: 165.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Main Upwell Fortizar Citadel & distant Tatara Refinery Complex
    let fort_pos = Vec3::new(-12.0, 0.0, 0.0);
    let fort_rot = Vec3::new(0.02, 0.58, -0.03);
    s.add("fortizar", fort_pos, 84.0, fort_rot, 3.85);
    s.add_ex(
        "tatara",
        Vec3::new(196.0, -28.0, -248.0),
        Vec3::splat(78.0),
        Vec3::new(0.05, -0.82, 0.04),
        3.4,
        Vec3::new(0.90, 0.94, 0.98),
        false,
    );

    // Docked Chimera Carrier tethered on the external capital slipway
    let chimera_pos = Vec3::new(46.0, -8.0, 38.0);
    let chimera_dir = Vec3::new(-0.82, 0.02, 0.57).normalize();
    add_ship(&mut s, "chimera", chimera_pos, 25.0, chimera_dir, 0.02, 3.3, 0.06);

    // 4x ORE Welder drones traversing the Chimera slipway hull with Beam::repair welding arcs
    let weld_col = Vec3::new(0.45, 1.05, 1.48);
    for k in 0..4 {
        let kf = k as f32;
        let sweep = (u * 1.4 + kf * 0.25).fract();
        let along = -9.0 + 18.0 * (0.5 - 0.5 * (sweep * TAU).cos());
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let y_lvl = if k < 2 { 4.8 } else { -4.4 };
        let contact = chimera_pos
            + chimera_dir * along
            + Vec3::new(side * 4.2, y_lvl, side * 3.0);
        let dpos = contact
            + Vec3::new(
                side * (5.2 + 0.9 * (u * 6.0 + kf).sin()),
                y_lvl.signum() * 3.8 + 0.8 * (u * 5.0 + kf * 1.4).cos(),
                side * 4.4,
            );
        let ddir = (contact - dpos).normalize();
        add_ship(&mut s, "welder", dpos, 2.3, ddir, 0.18 * (u * 7.0 + kf * 2.0).sin(), 3.2, 0.22);

        let arc_pwr = 0.72 + 0.28 * (u * TAU * 8.5 + kf * 1.7).sin();
        s.beams.push(Beam::repair(dpos + ddir * 1.25, contact, 1.15 * arc_pwr, kf * 0.27));
        s.burst(
            contact,
            2.6 * arc_pwr,
            weld_col,
            1.55 * arc_pwr,
            (u * 6.0 + kf * 0.31).fract(),
            BurstStyle::MuzzleFlash,
        );
        if k < 2 {
            s.light(contact - ddir * 0.8, 22.0, Vec3::new(0.38, 1.25, 1.85) * arc_pwr);
        }
    }

    // Dense Perimeter Trade & Industrial Convoys around the Fortizar
    let fort_local = Mat4::from_translation(fort_pos) * euler_yxz(fort_rot);
    let mut port = PortTraffic::new(&mut s, fort_local, u * 42.0 + 10.0);
    // Outbound freighter convoy
    port.line(
        Lane::new(
            Vec3::new(16.0, -14.0, 26.0),
            Vec3::new(34.0, -10.0, 82.0),
            Vec3::new(112.0, 14.0, 134.0),
            Vec3::new(285.0, 62.0, 185.0),
        ),
        false,
        58.0,
        12.0,
        5,
        true,
        true,
        false,
    );
    // Inbound industrial barges & freighters
    port.line(
        Lane::new(
            Vec3::new(-18.0, -14.0, 24.0),
            Vec3::new(-42.0, -18.0, 76.0),
            Vec3::new(-118.0, -28.0, 126.0),
            Vec3::new(-278.0, -64.0, 178.0),
        ),
        true,
        56.0,
        22.0,
        5,
        true,
        false,
        false,
    );
    // Fast commuter cruisers & frigates undocking upper-deck
    port.line(
        Lane::new(
            Vec3::new(8.0, 18.0, -22.0),
            Vec3::new(32.0, 28.0, -76.0),
            Vec3::new(98.0, 48.0, -138.0),
            Vec3::new(258.0, 84.0, -210.0),
        ),
        false,
        40.0,
        5.0,
        6,
        false,
        false,
        false,
    );
    // Through-traffic transit lane between Fortizar and Tatara
    port.line(
        Lane::new(
            Vec3::new(-220.0, 44.0, 165.0),
            Vec3::new(-64.0, 26.0, 72.0),
            Vec3::new(68.0, 6.0, -62.0),
            Vec3::new(225.0, -22.0, -225.0),
        ),
        false,
        66.0,
        17.0,
        6,
        false,
        false,
        true,
    );
    // Perimeter defense patrol
    port.patrol(
        Vec3::new(-235.0, 52.0, 118.0),
        Vec3::new(235.0, 28.0, 112.0),
        Vec3::new(0.0, -20.0, -26.0),
        54.0,
        6.0,
    );

    // Architectural Upwell cyan & warm slipway bounce lights
    s.light(fort_pos + Vec3::new(28.0, 16.0, 32.0), 68.0, Vec3::new(0.24, 0.78, 1.32));
    s.light(fort_pos + Vec3::new(-26.0, 22.0, 28.0), 62.0, Vec3::new(0.20, 0.65, 1.15));
    s.light(chimera_pos + Vec3::new(-10.0, 12.0, 14.0), 52.0, Vec3::new(1.15, 0.72, 0.34));
    s
}

/// 42: The Glass Spire — Amarr Prime Honor Guard
/// Ceremonial golden procession of Avatar, Aeon, Apocalypses, and Punishers past Amarr Cathedral station.
pub fn the_glass_spire(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-156.0, 42.0, 224.0).lerp(Vec3::new(112.0, 16.0, 198.0), u),
            Vec3::new(-10.0, 6.0, -2.0).lerp(Vec3::new(18.0, 2.0, 12.0), u),
            39.0,
            -0.11 + 0.19 * u,
        ),
        sun: Vec3::new(0.32, 0.34, -0.88),
        sunlight: Vec3::new(10.2, 6.8, 3.2),
        sun_glare: 0.96,
        disc: 0.068,
        spectral_type: "amber",
        ambient: Vec3::new(0.16, 0.17, 0.21),
        bounce: Vec3::new(0.24, 0.21, 0.17),
        fill_axis: Vec3::new(-0.52, -0.26, 0.82),
        sky: "a07",
        sky_tint: Vec3::new(0.92, 0.78, 0.64),
        sky_yaw: 0.52 + 0.02 * u,
        sky_lift: Vec3::new(0.008, 0.005, 0.002),
        stars: 0.64,
        exposure: 1.07,
        bloom: 0.162,
        shadow_center: Vec3::new(4.0, 2.0, 8.0),
        shadow_size: 168.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    // Towering Amarr Cathedral Station (as7) gleaming in golden light
    let spire_pos = Vec3::new(-52.0, 14.0, -48.0);
    s.add("as7", spire_pos, 108.0, Vec3::new(0.03, -0.82, 0.05), 7.2);

    // Ceremonial Golden Procession gliding stately past the cathedral
    let proc_dir = Vec3::new(0.92, 0.08, 0.38).normalize();
    let proc_right = Vec3::Y.cross(proc_dir).normalize();
    let march = proc_dir * (52.0 * u);

    let avatar_pos = Vec3::new(-14.0, -8.0, 24.0) + march;
    let aeon_pos = Vec3::new(-56.0, 22.0, 4.0) + march;
    let apoc1_pos = avatar_pos + proc_dir * 26.0 + proc_right * 28.0 + Vec3::new(0.0, 6.0, 0.0);
    let apoc2_pos = avatar_pos + proc_dir * 18.0 - proc_right * 30.0 + Vec3::new(0.0, -9.0, 0.0);

    add_ship(&mut s, "avatar", avatar_pos, 64.0, proc_dir, -0.06 + 0.04 * u, 4.8, 0.42);
    add_ship(&mut s, "aeon", aeon_pos, 34.0, proc_dir, -0.04 + 0.04 * u, 4.4, 0.44);
    add_ship(&mut s, "apocalypse", apoc1_pos, 18.5, proc_dir, -0.08, 4.5, 0.48);
    add_ship(&mut s, "apocalypse", apoc2_pos, 18.0, proc_dir, 0.07, 4.5, 0.48);

    // 4x Punisher ceremonial outriders in razor-crisp diamond formation ahead of the Avatar
    let punisher_offsets = [
        proc_dir * 52.0 + Vec3::new(0.0, 3.0, 0.0),
        proc_dir * 42.0 + proc_right * 15.0 + Vec3::new(0.0, 9.0, 0.0),
        proc_dir * 42.0 - proc_right * 15.0 + Vec3::new(0.0, -5.0, 0.0),
        proc_dir * 32.0 + proc_right * 22.0 + Vec3::new(0.0, -10.0, 0.0),
    ];
    for (k, &off) in punisher_offsets.iter().enumerate() {
        let bob = Vec3::new(0.0, 0.8 * (u * TAU + k as f32 * 1.3).sin(), 0.0);
        add_ship(
            &mut s,
            "punisher",
            avatar_pos + off + bob,
            5.6,
            proc_dir,
            -0.10 + 0.06 * (k % 2) as f32,
            4.6,
            0.58,
        );
    }

    // Subtle ceremonial cathedral patrol & pilgrim traffic
    let mut transit = PortTraffic::new(&mut s, Mat4::IDENTITY, u * 43.0 + 4.0);
    transit.patrol(
        Vec3::new(-225.0, 54.0, -76.0),
        Vec3::new(205.0, 26.0, -68.0),
        Vec3::new(0.0, 14.0, 24.0),
        58.0,
        9.0,
    );
    transit.line(
        Lane::new(
            Vec3::new(-195.0, -28.0, -145.0),
            Vec3::new(-98.0, -14.0, -72.0),
            Vec3::new(42.0, -22.0, -96.0),
            Vec3::new(210.0, 8.0, -165.0),
        ),
        false,
        74.0,
        15.0,
        5,
        false,
        false,
        true,
    );

    // Warm ceremonial solar/cathedral glints & golden rim lights
    let gold_glint = Vec3::new(1.52, 1.10, 0.42);
    s.burst(
        spire_pos + Vec3::new(14.0, 42.0, 12.0),
        14.0 + 2.0 * (u * TAU * 2.0).sin(),
        gold_glint,
        1.15,
        u * 0.8,
        BurstStyle::CynoFlare,
    );
    s.light(spire_pos + Vec3::new(36.0, 24.0, 42.0), 115.0, Vec3::new(1.85, 1.24, 0.46));
    s.light(avatar_pos + Vec3::new(12.0, 18.0, 26.0), 86.0, Vec3::new(1.55, 1.05, 0.42));
    s.light(aeon_pos + Vec3::new(-16.0, 14.0, 22.0), 72.0, Vec3::new(0.42, 0.72, 1.25));
    s
}

/// 43: Iron Fleet — Lonetrek Caldari Navy Review
/// Precision naval parade of Leviathan, Wyvern, Phoenixes, Rokhs, and Merlins over a frozen tundra world.
pub fn iron_fleet(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(150.0, 38.0, 180.0).lerp(Vec3::new(-108.0, 12.0, 168.0), u),
            Vec3::new(6.0, 2.0, 0.0).lerp(Vec3::new(-12.0, 0.0, 8.0), u),
            38.0,
            0.10 - 0.19 * u,
        ),
        sun: Vec3::new(-0.78, 0.36, 0.50),
        sunlight: Vec3::new(5.4, 7.6, 11.0),
        sun_glare: 0.64,
        disc: 0.026,
        spectral_type: "blue",
        ambient: Vec3::new(0.15, 0.23, 0.36),
        bounce: Vec3::new(0.18, 0.32, 0.52),
        fill_axis: Vec3::new(0.74, 0.18, -0.62),
        sky: "c12",
        sky_tint: Vec3::new(0.76, 0.90, 1.18),
        sky_yaw: 0.31 + 0.02 * u,
        stars: 1.42,
        exposure: 1.09,
        bloom: 0.142,
        shadow_center: Vec3::new(0.0, 2.0, 4.0),
        shadow_size: 170.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Frozen tundra world gleaming under steel-blue starlight
    s.planet(
        "tundra",
        Vec3::new(-2420.0, -3520.0, -3240.0),
        2860.0,
        Vec3::new(-0.26, 1.14 + u * 0.052, -0.44),
        Some(Vec3::new(0.06, 0.29, 0.72)),
        Some(Vec3::new(0.58, 0.77, 0.98)),
        0.95,
    );

    // Razor-aligned Caldari Navy Parade Formation cruising along a crisp vector
    let heading = Vec3::new(0.95, 0.02, 0.30).normalize();
    let right = Vec3::Y.cross(heading).normalize();
    let cruise = heading * (48.0 * u);

    let levi_pos = Vec3::new(-28.0, 2.0, -14.0) + cruise;
    let wyvern_pos = levi_pos - heading * 18.0 - right * 46.0 + Vec3::new(0.0, 22.0, 0.0);
    let phoenix1_pos = levi_pos + heading * 24.0 + right * 38.0 + Vec3::new(0.0, -14.0, 0.0);
    let phoenix2_pos = levi_pos + heading * 24.0 - right * 38.0 + Vec3::new(0.0, -10.0, 0.0);

    add_ship(&mut s, "leviathan", levi_pos, 68.0, heading, 0.02, 5.1, 0.48);
    add_ship(&mut s, "wyvern", wyvern_pos, 36.0, heading, 0.02, 4.6, 0.50);
    add_ship(&mut s, "phoenix", phoenix1_pos, 25.0, heading, 0.03, 4.5, 0.52);
    add_ship(&mut s, "phoenix", phoenix2_pos, 25.0, heading, -0.03, 4.5, 0.52);

    // 3x Rokh battleship vanguard wedge
    let rokh_offsets = [
        heading * 58.0 + Vec3::new(0.0, 6.0, 0.0),
        heading * 46.0 + right * 22.0 + Vec3::new(0.0, 12.0, 0.0),
        heading * 46.0 - right * 22.0 + Vec3::new(0.0, 12.0, 0.0),
    ];
    for &off in &rokh_offsets {
        add_ship(&mut s, "rokh", levi_pos + off, 16.5, heading, 0.0, 4.3, 0.58);
    }

    // 4x Merlin precision interceptor diamond skimming ahead
    let merlin_offsets = [
        heading * 82.0 + Vec3::new(0.0, -2.0, 0.0),
        heading * 74.0 + right * 11.0 + Vec3::new(0.0, 2.0, 0.0),
        heading * 74.0 - right * 11.0 + Vec3::new(0.0, 2.0, 0.0),
        heading * 66.0 + Vec3::new(0.0, -6.0, 0.0),
    ];
    for &off in &merlin_offsets {
        add_ship(&mut s, "merlin", levi_pos + off, 5.8, heading, 0.0, 4.2, 0.68);
    }

    // Subtle synchronized Caldari Navy formation strobe beacons & steel-blue hull lighting
    let nav_cyan = Vec3::new(0.32, 0.94, 1.52);
    let nav_pulse = 0.55 + 0.45 * (u * TAU * 3.0).sin().powi(2);
    s.burst(
        levi_pos + heading * 28.0 + Vec3::new(0.0, 10.0, 0.0),
        5.5,
        nav_cyan,
        1.15 * nav_pulse,
        u * 2.0,
        BurstStyle::MuzzleFlash,
    );
    s.burst(
        wyvern_pos + heading * 14.0 + Vec3::new(0.0, 6.0, 0.0),
        4.2,
        nav_cyan,
        1.05 * nav_pulse,
        u * 2.0 + 0.25,
        BurstStyle::MuzzleFlash,
    );

    s.light(levi_pos + Vec3::new(26.0, 22.0, 32.0), 96.0, Vec3::new(0.34, 1.28, 2.45));
    s.light(wyvern_pos + Vec3::new(16.0, 12.0, 24.0), 76.0, Vec3::new(0.30, 1.15, 2.20));
    s.light(phoenix1_pos + Vec3::new(12.0, -6.0, 18.0), 68.0, Vec3::new(1.25, 0.68, 0.28));
    s
}
