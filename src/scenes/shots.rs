use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::battles_fleet;
use crate::scenes::battles_ops;
use crate::scenes::spectacles;
use crate::scenes::traffic::{Lane, PortTraffic, traffic_at_jita, traffic_at_keep, traffic_at_yard};
use crate::scenes::{Actor, Beam, Scene, Shot, Viewpoint, euler_yxz};

/// All 54 pure EVE Online scenes.
pub const SHOTS: &[Shot] = &[
    Shot { name: "Golden hour", region: "Amarr space", build: sovereign },
    Shot { name: "Bastion", region: "Amarr station", build: citadel },
    Shot { name: "Solar tide", region: "The inner system", build: corona },
    Shot { name: "Burning sky", region: "Caldari patrol", build: approach },
    Shot { name: "Undercurrent", region: "Gallente patrol", build: green_wing },
    Shot { name: "Night watch", region: "Minmatar patrol", build: outrider },
    Shot { name: "Red shift", region: "The outer system", build: redshift },
    Shot { name: "Trade winds", region: "Jita IV – Moon 4", build: jita },
    Shot { name: "Sanctuary", region: "Upwell Keepstar", build: keepstar },
    Shot { name: "Apotheosis", region: "Amarr", build: avatar },
    Shot { name: "Silent running", region: "The Forge", build: leviathan },
    Shot { name: "Survey", region: "Sisters of EVE", build: stratios },
    Shot { name: "Lagrange", region: "Gallente space", build: nyx },
    Shot { name: "The long dark", region: "Angel Cartel", build: machariel },
    Shot { name: "Convergence", region: "Pochven", build: triglavian },
    Shot { name: "Ember sea", region: "Minmatar space", build: ragnarok },
    Shot { name: "Moon four", region: "Jita IV • Caldari Navy", build: assembly_plant },
    Shot { name: "Two towers", region: "Upwell Keepstar", build: fortress },
    Shot { name: "Departure window", region: "Jita IV • Main undock", build: undock },
    Shot { name: "In formation", region: "Keepstar • Flight deck", build: flight_deck },
    Shot { name: "Convoy", region: "Jita IV • Charon departure", build: convoy },
    Shot { name: "Final approach", region: "Upwell Keepstar • Inbound", build: final_approach },
    Shot { name: "The yards", region: "Caldari construction yard", build: yard },
    Shot { name: "Service call", region: "Obelisk • ORE drones", build: service },
    // 14 Epic EVE Online Fleet Battles & Skirmishes (24..37)
    Shot { name: "Judgment Day", region: "Bleak Lands • Amarr–Minmatar", build: battles_fleet::judgment_day },
    Shot { name: "Shattered Throne", region: "B-R5RB • Titan Doomsday", build: battles_fleet::shattered_throne },
    Shot { name: "Dreadbomb", region: "Delve • Keepstar Siege", build: battles_fleet::dreadbomb },
    Shot { name: "Railgun Alley", region: "Black Rise • Caldari–Gallente", build: battles_fleet::railgun_alley },
    Shot { name: "Triangle of Fire", region: "Pochven • Triglavian Ambush", build: battles_fleet::triangle_of_fire },
    Shot { name: "Swarming Skies", region: "Fountain • Supercarrier Clash", build: battles_fleet::swarming_skies },
    Shot { name: "Bastion Stand", region: "Molden Heath • Marauder Stand", build: battles_fleet::bastion_stand },
    Shot { name: "Gate Camp", region: "Rancer • Lowsec Ambush", build: battles_fleet::gate_camp },
    Shot { name: "Blood Harvest", region: "Delve • Blood Raider Raid", build: battles_fleet::blood_harvest },
    Shot { name: "Incursion", region: "Domain • Sansha's Nation", build: battles_fleet::incursion },
    Shot { name: "Echoes of Anoikis", region: "J-Space • Shattered Wormhole", build: battles_ops::echoes_of_anoikis },
    Shot { name: "Missile Storm", region: "Venal • Guristas Ambush", build: battles_ops::missile_storm },
    Shot { name: "Retribution", region: "Uedama • CONCORD Response", build: battles_ops::retribution },
    Shot { name: "Broadside", region: "Syndicate • Serpentis vs Mordu", build: battles_ops::broadside },
    // 16 New Eden Operations, Monuments & Deep-Space Spectacles (38..53)
    Shot { name: "Cynosural", region: "Nullsec • Titan Bridge", build: battles_ops::cynosural },
    Shot { name: "Moon Fracture", region: "Metropolis • Rorqual Belt", build: battles_ops::moon_fracture },
    Shot { name: "Stargate Transit", region: "The Forge • Jump Gate", build: battles_ops::stargate_transit },
    Shot { name: "Fortizar Foundry", region: "Perimeter • Upwell Citadel", build: battles_ops::fortizar_foundry },
    Shot { name: "The Glass Spire", region: "Amarr Prime • Honor Guard", build: battles_ops::the_glass_spire },
    Shot { name: "Iron Fleet", region: "Lonetrek • Caldari Navy Review", build: battles_ops::iron_fleet },
    Shot { name: "Vertical Rust", region: "Heimatar • Minmatar Drydock", build: spectacles::vertical_rust },
    Shot { name: "Emerald Tide", region: "Essence • Gallente Sovereign", build: spectacles::emerald_tide },
    Shot { name: "Ring Skimmer", region: "Placid • Gas Giant Horizon", build: spectacles::ring_skimmer },
    Shot { name: "Thera Rift", region: "Thera • Wormhole Anomaly", build: spectacles::thera_rift },
    Shot { name: "Night Market", region: "Jita IV • Nocturnal Approach", build: spectacles::night_market },
    Shot { name: "Skyward Shield", region: "Genesis • Upwell Bastion", build: spectacles::skyward_shield },
    Shot { name: "Legion Patrol", region: "Pure Blind • Mordu's Legion", build: spectacles::legion_patrol },
    Shot { name: "Drydock Overhaul", region: "Sinq Laison • Capital Repair", build: spectacles::drydock_overhaul },
    Shot { name: "Silent Convoy", region: "Aridia • Deep-Space Hauler", build: spectacles::silent_convoy },
    Shot { name: "Pochven Pilgrimage", region: "Krai Perun • Triglavian Conduit", build: spectacles::pochven_pilgrimage },
];

const _: () = assert!(SHOTS.len() == crate::settings::SCENE_COUNT);

fn sovereign(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(183.0, 46.0, 111.0).lerp(Vec3::new(137.0, 13.0, -64.0), u), Vec3::new(0.0, 0.0, 5.0), 37.0, -0.19 + 0.23 * u),
        sun: Vec3::new(0.24, 0.335, 0.935),
        sunlight: Vec3::new(8.67, 6.21, 4.35),
        sun_glare: 0.94,
        ambient: Vec3::new(0.12, 0.176, 0.265),
        bounce: Vec3::new(0.174, 0.264, 0.48),
        fill_axis: Vec3::new(0.65, -0.38, -0.9),
        sky: "a13",
        sky_tint: Vec3::new(0.56, 0.56, 0.64),
        sky_yaw: 0.64,
        stars: 0.6,
        exposure: 1.04,
        bloom: 0.14,
        seconds: u * 37.0,
        ..Default::default()
    };
    s.add("ab2", Vec3::ZERO, 72.0, Vec3::new(0.0, 0.0, -0.06), 6.2);
    s.add("af1", Vec3::new(40.0, 13.0, 58.0 * u - 52.0), 6.0, Vec3::new(0.0, -0.24, -0.12), 5.5);
    s
}

fn citadel(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-174.0, 61.0, 205.0).lerp(Vec3::new(7.0, 19.0, 232.0), u), Vec3::new(0.0, 4.0, 0.0), 50.0, 0.2 - u * 0.38),
        sun: Vec3::new(-0.55, 0.37, 0.63),
        sunlight: Vec3::new(5.9, 4.45, 2.95),
        ambient: Vec3::new(0.091, 0.158, 0.24),
        bounce: Vec3::new(0.095, 0.17, 0.31),
        fill_axis: Vec3::new(0.6, -0.18, 0.39),
        sky: "a03",
        sky_tint: Vec3::new(0.84, 0.79, 0.82),
        sky_yaw: 0.63,
        stars: 1.04,
        exposure: 1.12,
        bloom: 0.137,
        seconds: u * 39.0,
        ..Default::default()
    };
    s.add("as7", Vec3::ZERO, 96.0, Vec3::new(0.04, -1.14, 0.09), 7.9);
    s.add("ab2", Vec3::new(-68.0 + 92.0 * u, -8.0, 111.0), 14.0, Vec3::new(0.09, 1.73, 0.08), 6.0);
    let mut transit = PortTraffic::new(&mut s, Mat4::IDENTITY, 43.0 * u);
    transit.patrol(Vec3::new(-220.0, 33.0, 89.0), Vec3::new(210.0, -44.0, 96.0), Vec3::new(0.0, 9.0, 28.0), 54.0, 7.0);
    transit.line(Lane::new(Vec3::new(189.0, 13.0, -128.0), Vec3::new(105.0, -31.0, 30.0), Vec3::new(74.0, -48.0, 113.0), Vec3::new(-196.0, 5.0, 147.0)), true, 79.0, 17.0, 7, true, false, false);
    transit.line(Lane::new(Vec3::new(-183.0, 19.0, -178.0), Vec3::new(-143.0, 3.0, -29.0), Vec3::new(-92.0, 7.0, 91.0), Vec3::new(182.0, 54.0, 137.0)), false, 68.0, 13.0, 7, false, false, false);
    s
}

fn corona(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-47.0, 24.0, 165.0).lerp(Vec3::new(39.0, 18.0, 175.0), u), Vec3::ZERO, 41.0, -0.12 + u * 0.19),
        sun: Vec3::new(-0.124, -0.054, -1.0),
        sunlight: Vec3::new(6.2, 10.3, 17.9),
        sun_glare: 0.76,
        disc: 0.244,
        spectral_type: "blue",
        ambient: Vec3::new(0.065, 0.11, 0.22),
        bounce: Vec3::new(0.052, 0.102, 0.165),
        fill_axis: Vec3::new(-0.49, 0.34, 0.6),
        sky: "c04",
        sky_tint: Vec3::new(0.79, 0.96, 1.27),
        sky_lift: Vec3::new(0.002, 0.005, 0.01),
        sky_yaw: 0.165,
        stars: 1.21,
        exposure: 1.0,
        bloom: 0.142,
        seconds: u * 42.0,
        ..Default::default()
    };
    s.add("stratios", Vec3::new(56.0 - 31.0 * u, -8.0, 0.0), 31.0, Vec3::new(0.02, -1.21, 0.12), 4.1);
    s.add("astero", Vec3::new(28.0 - 36.0 * u, -17.0, 32.0), 5.2, Vec3::new(0.01, -1.15, 0.06), 3.7);
    s.add("astero", Vec3::new(26.0 - 39.0 * u, 5.0, 19.0), 4.7, Vec3::new(0.0, -1.14, 0.09), 3.4);
    s
}

fn approach(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-46.0, 36.0, 135.0).lerp(Vec3::new(63.0, -8.0, 153.0), u), Vec3::new(-2.0, 2.0, 0.0), 39.0, 0.06 - u * 0.21),
        sun: Vec3::new(0.82, 0.23, -0.63),
        sunlight: Vec3::new(4.88, 6.7, 9.4),
        spectral_type: "blue",
        sun_glare: 0.49,
        ambient: Vec3::new(0.29, 0.399, 0.57),
        bounce: Vec3::new(0.38, 0.65, 0.83),
        fill_axis: Vec3::new(-0.32, 0.41, 0.86),
        sky: "c05",
        sky_tint: Vec3::new(0.94, 1.04, 1.27),
        sky_yaw: 0.247,
        stars: 1.22,
        exposure: 1.09,
        bloom: 0.162,
        seconds: 41.0 * u,
        ..Default::default()
    };
    s.add("cc3", Vec3::new(6.0, 0.0, 0.0), 61.0, Vec3::new(-0.071, 1.255, 0.18), 5.13);
    s.light(Vec3::new(-23.0, 12.0, 26.0), 48.0, Vec3::new(0.34, 1.49, 3.1));
    s.light(Vec3::new(28.0, 1.0, 15.0), 34.0, Vec3::new(2.16, 1.17, 0.34));
    s.add("raven", Vec3::new(-71.0 + 33.0 * u, 21.0, -54.0), 22.0, Vec3::new(0.04, 1.31, 0.15), 3.34);
    s.add("escort1", Vec3::new(-28.0 + 39.0 * u, -12.0, 33.0), 7.4, Vec3::new(0.053, 1.4, 0.08), 3.21);
    s
}

fn green_wing(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(112.0, 54.0, 124.0).lerp(Vec3::new(31.0, -2.0, 169.0), u), Vec3::new(-3.0, 4.0, 0.0), 41.0, -0.24 + 0.28 * u),
        sun: Vec3::new(-0.41, 0.57, 0.67),
        sunlight: Vec3::new(6.7, 7.91, 6.21),
        sun_glare: 0.47,
        ambient: Vec3::new(0.13, 0.28, 0.31),
        bounce: Vec3::new(0.131, 0.24, 0.313),
        fill_axis: Vec3::new(0.62, 0.41, -0.7),
        sky: "g01",
        sky_tint: Vec3::new(0.45, 0.61, 0.81),
        sky_yaw: 0.241,
        stars: 1.1,
        exposure: 1.05,
        bloom: 0.145,
        seconds: 43.0 * u,
        ..Default::default()
    };
    s.add("gc3", Vec3::new(9.0, 3.0, -5.0), 46.0, Vec3::new(0.04, -1.15, -0.18), 4.61);
    s.add("thanatos", Vec3::new(-64.0 - 32.0 * u, -18.0, -129.0), 65.0, Vec3::new(0.0, -1.25, -0.08), 3.37);
    s.planet("terra", Vec3::new(-3881.0, -3340.0, -2401.0), 2570.0, Vec3::new(0.032, 2.16 + 0.069 * u, -0.52), Some(Vec3::new(0.042, 0.38, 0.41)), Some(Vec3::new(0.7, 1.09, 0.93)), 0.6);
    s
}

fn outrider(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-98.0, 22.0, 142.0).lerp(Vec3::new(39.0, 53.0, 112.0), u), Vec3::new(3.0, 1.0, 0.0), 37.0, 0.19 - 0.2 * u),
        sun: Vec3::new(0.11, 0.27, -0.91),
        sunlight: Vec3::new(11.0, 5.32, 2.12),
        disc: 0.05,
        sun_glare: 0.79,
        ambient: Vec3::new(0.201, 0.258, 0.39),
        bounce: Vec3::new(0.165, 0.26, 0.46),
        fill_axis: Vec3::new(-0.67, -0.08, 0.95),
        sky: "m01",
        sky_tint: Vec3::new(1.07, 0.94, 0.9),
        sky_yaw: 0.19,
        stars: 1.27,
        exposure: 1.13,
        bloom: 0.131,
        seconds: 40.0 * u,
        ..Default::default()
    };
    s.add("mc1", Vec3::new(4.0, 0.0, 0.0), 51.0, Vec3::new(0.16, 1.21, 0.28), 5.2);
    s.add("mc1", Vec3::new(-48.0 + 22.0 * u, 15.0, -51.0), 28.0, Vec3::new(0.04, 1.07, 0.24), 4.56);
    s.planet("selene", Vec3::new(2320.0, -3468.0, -4720.0), 2330.0, Vec3::new(0.27, 1.91 + u * 0.06, -0.12), None, Some(Vec3::new(0.72, 0.39, 0.27)), 0.942);
    s
}

fn redshift(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(117.0, -49.0, 125.0).lerp(Vec3::new(-12.0, 28.0, 155.0), u), Vec3::new(2.0, -2.0, -2.0), 36.0, 0.062 - 0.22 * u),
        sun: Vec3::new(-0.87, -0.1, -0.36),
        sunlight: Vec3::new(9.24, 2.7, 1.34),
        sun_glare: 0.87,
        spectral_type: "ember",
        ambient: Vec3::new(0.164, 0.16, 0.23),
        bounce: Vec3::new(0.159, 0.26, 0.41),
        fill_axis: Vec3::new(0.716, 0.46, 0.9),
        sky: "c02",
        sky_tint: Vec3::new(0.96, 0.42, 0.54),
        sky_yaw: 0.652,
        stars: 1.22,
        exposure: 1.13,
        bloom: 0.184,
        seconds: u * 41.0,
        ..Default::default()
    };
    s.add("tgc", Vec3::new(2.0, 0.0, 1.0), 57.0, Vec3::new(-0.24, -1.41, 0.13), 6.38);
    s.light(Vec3::new(-26.0, 26.0, 21.0), 54.0, Vec3::new(0.71, 1.12, 2.3));
    s.add("vigil", Vec3::new(116.0 - 52.0 * u, -6.0, -122.0), 69.0, Vec3::new(0.09, -1.36, 0.29), 3.87);
    s.light(Vec3::new(30.0, 5.0, 10.0), 40.0, Vec3::new(4.7, 0.199, 0.036));
    s
}

fn jita(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(103.0, 62.0, 118.0).lerp(Vec3::new(120.0, 29.0, 12.0), u), Vec3::new(-13.0, 27.0, 6.0).lerp(Vec3::new(5.0, 30.0, 15.0), u), 47.0, 0.115 - 0.18 * u),
        sun: Vec3::new(-0.62, 0.35, -0.18),
        sunlight: Vec3::new(7.2, 7.68, 8.66),
        sun_glare: 0.74,
        ambient: Vec3::new(0.096, 0.205, 0.34),
        bounce: Vec3::new(0.18, 0.248, 0.34),
        fill_axis: Vec3::new(0.31, 0.25, 0.94),
        sky: "c01",
        sky_tint: Vec3::new(0.86, 1.0, 1.23),
        sky_yaw: 0.45,
        stars: 0.46,
        exposure: 1.07,
        bloom: 0.15,
        seconds: u * 44.0,
        shadow_size: 110.0,
        ..Default::default()
    };
    s.planet("terra", Vec3::new(-4690.0, -3800.0, -3300.0), 3750.0, Vec3::new(0.18, 4.46 + u * 0.12, 0.28), Some(Vec3::new(0.025, 0.3, 0.71)), Some(Vec3::new(0.42, 0.72, 0.98)), 0.65);
    s.add("jita", Vec3::ZERO, 84.0, Vec3::ZERO, 4.07);
    traffic_at_jita(&mut s, u * 42.0 + 11.0);
    s.add("leviathan", Vec3::new(78.0, 44.0, -21.0).lerp(Vec3::new(64.0, 41.0, 14.0), u), 10.5, Vec3::new(0.04, -0.31, 0.1), 2.8);
    // Subtle authentic Caldari Navy cyan undock & trade-bay bounce lights (matching in-game Jita 4-4)
    s.light(Vec3::new(35.0, 42.0, 0.0), 42.0, Vec3::new(0.20, 0.65, 1.15));
    s.light(Vec3::new(-4.0, 54.0, 17.0), 38.0, Vec3::new(0.18, 0.85, 1.10));
    s.light(Vec3::new(18.0, 27.0, 38.0), 34.0, Vec3::new(0.45, 0.68, 0.95));
    s
}

fn keepstar(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(94.0, 27.0, 202.0).lerp(Vec3::new(-81.0, 9.0, 155.0), u), Vec3::new(-18.0, 8.0, 0.0).lerp(Vec3::new(-11.0, 5.0, 8.0), u), 44.0, -0.16 + 0.19 * u),
        sun: Vec3::new(0.19, 0.158, -1.0),
        sunlight: Vec3::new(11.5, 5.47, 2.03),
        sun_glare: 0.84,
        disc: 0.025,
        ambient: Vec3::new(0.143, 0.205, 0.39),
        bounce: Vec3::new(0.17, 0.31, 0.52),
        fill_axis: Vec3::new(-0.65, 0.09, 0.92),
        sky: "g01",
        sky_tint: Vec3::new(0.71, 0.79, 0.93),
        sky_yaw: 0.63,
        stars: 0.5,
        exposure: 1.16,
        bloom: 0.155,
        seconds: u * 40.0,
        shadow_size: 110.0,
        ..Default::default()
    };
    s.planet("gas", Vec3::new(-2950.0, -1706.0, -4412.0), 1945.0, Vec3::new(-0.13, 0.42 + 0.056 * u, 0.4), Some(Vec3::new(0.11, 0.27, 0.67)), Some(Vec3::new(0.46, 0.71, 1.0)), 1.0);
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::new(0.03, 0.62, -0.09), 5.15);
    traffic_at_keep(&mut s, u * 42.0 + 14.0);
    s.add("nyx", Vec3::new(-80.0, -9.0, 92.0).lerp(Vec3::new(-16.0, -7.0, 88.0), u), 12.0, Vec3::new(0.14, 1.75, 0.18), 3.4);
    s.light(Vec3::new(0.0, 14.0, 32.0), 75.0, Vec3::new(0.22, 0.45, 0.95));
    s.light(Vec3::new(14.0, -7.0, 45.0), 36.0, Vec3::new(1.15, 0.62, 0.28));
    s
}

fn avatar(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-130.0, 54.0, 194.0).lerp(Vec3::new(46.0, 14.0, 154.0), u), Vec3::ZERO, 39.0, -0.22 + 0.34 * u),
        sun: Vec3::new(-0.44, 0.24, -1.0),
        sunlight: Vec3::new(10.6, 5.74, 1.95),
        sun_glare: 0.83,
        disc: 0.116,
        ambient: Vec3::new(0.148, 0.164, 0.279),
        bounce: Vec3::new(0.097, 0.116, 0.175),
        fill_axis: Vec3::new(0.43, -0.3, 0.84),
        sky: "a01",
        sky_tint: Vec3::new(0.63, 0.64, 0.74),
        sky_yaw: 0.45,
        stars: 1.06,
        exposure: 1.07,
        bloom: 0.147,
        seconds: u * 47.0,
        shadow_size: 115.0,
        ..Default::default()
    };
    s.add("avatar", Vec3::new(3.0, -7.0, 0.0), 71.0, Vec3::new(0.02, -1.35, 0.17), 4.0);
    s.add("ab2", Vec3::new(39.0 - 29.0 * u, 16.0, -32.0), 14.0, Vec3::new(0.01, -1.33, 0.09), 4.0);
    s.add("af1", Vec3::new(53.0 - 55.0 * u, -3.0, 55.0), 4.4, Vec3::new(-0.02, -1.27, 0.05), 6.0);
    s.light(Vec3::new(-29.0, 12.0, 16.0), 49.0, Vec3::new(0.86, 0.63, 0.32));
    s.light(Vec3::new(55.0, -6.0, -20.0), 56.0, Vec3::new(0.1, 0.32, 0.79));
    s
}

fn leviathan(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(108.0, 39.0, 94.0).lerp(Vec3::new(164.0, 24.0, -25.0), u), Vec3::new(4.0, 4.0, 20.0).lerp(Vec3::new(6.0, 0.0, -12.0), u), 39.0, -0.24 + u * 0.21),
        sun: Vec3::new(-0.88, 0.27, 0.4),
        sunlight: Vec3::new(5.2, 7.75, 11.4),
        spectral_type: "white",
        sun_glare: 0.63,
        ambient: Vec3::new(0.169, 0.236, 0.343),
        bounce: Vec3::new(0.23, 0.39, 0.61),
        fill_axis: Vec3::new(0.87, 0.21, -0.32),
        sky: "c02",
        sky_tint: Vec3::new(0.55, 0.64, 0.87),
        sky_yaw: 0.279,
        stars: 1.35,
        exposure: 1.18,
        bloom: 0.144,
        seconds: u * 45.0,
        ..Default::default()
    };
    s.add("leviathan", Vec3::ZERO, 76.0, Vec3::new(0.0, 0.04, 0.03), 5.26);
    s.light(Vec3::new(28.0, 25.0, 34.0), 53.0, Vec3::new(0.34, 1.46, 2.7));
    s.light(Vec3::new(26.0, -8.0, -29.0), 43.0, Vec3::new(1.56, 0.62, 0.24));
    s.planet("tundra", Vec3::new(-4310.0, -4340.0, 710.0), 3440.0, Vec3::new(-0.29, 1.28 + 0.067 * u, -0.52), Some(Vec3::new(0.08, 0.33, 0.78)), Some(Vec3::new(0.54, 0.71, 0.95)), 0.8);
    s.add("raven", Vec3::new(42.0, -6.0, 59.0 * u - 37.0), 8.0, Vec3::new(0.06, 0.06, -0.13), 4.1);
    s.add("escort1", Vec3::new(44.0, -1.0, 68.0 * u - 43.0), 3.0, Vec3::new(0.05, 0.04, -0.11), 3.0);
    s.add("escort1", Vec3::new(51.0, -5.0, 66.0 * u - 46.0), 3.0, Vec3::new(0.05, 0.04, -0.11), 3.0);
    s
}

fn stratios(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-111.0, 109.0, 117.0).lerp(Vec3::new(13.0, 55.0, 164.0), u), Vec3::new(-3.0, 0.0, 0.0), 42.0, 0.18 - 0.24 * u),
        sun: Vec3::new(0.81, 0.12, -0.71),
        sunlight: Vec3::new(3.9, 3.25, 2.65),
        sun_glare: 0.51,
        disc: 0.033,
        ambient: Vec3::new(0.113, 0.125, 0.196),
        bounce: Vec3::new(0.08, 0.154, 0.213),
        fill_axis: Vec3::new(-0.69, -0.21, 0.44),
        sky: "g02",
        sky_tint: Vec3::new(0.93, 0.95, 0.97),
        sky_yaw: 0.21,
        stars: 0.98,
        exposure: 1.16,
        bloom: 0.129,
        seconds: 42.0 * u,
        ..Default::default()
    };
    s.add("stratios", Vec3::new(-1.0, -2.0, 0.0), 53.0, Vec3::new(0.05, -1.12, -0.29), 3.0);
    s.light(Vec3::new(-12.0, 21.0, 9.0), 44.0, Vec3::new(0.88, 0.61, 0.45));
    s.add("astero", Vec3::new(21.0 - 49.0 * u, -1.0, 31.0 - 5.0 * u), 7.5, Vec3::new(0.06, -1.65, -0.24), 3.1);
    s.planet("terra", Vec3::new(3496.0, -3132.0, -3070.0), 2380.0, Vec3::new(0.25, 0.23 + 0.068 * u, 0.52), Some(Vec3::new(0.042, 0.28, 0.52)), Some(Vec3::new(0.91, 0.91, 0.96)), 1.0);
    s
}

fn nyx(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(119.0, 97.0, 146.0).lerp(Vec3::new(-66.0, 68.0, 132.0), u), Vec3::ZERO, 40.0, 0.09 - u * 0.32),
        sun: Vec3::new(0.63, 0.32, -0.58),
        sunlight: Vec3::new(6.1, 7.9, 10.3),
        sun_glare: 0.71,
        ambient: Vec3::new(0.18, 0.22, 0.42),
        bounce: Vec3::new(0.37, 0.21, 0.15),
        fill_axis: Vec3::new(-0.48, 0.14, 0.52),
        sky: "g01",
        sky_tint: Vec3::new(0.66, 0.67, 0.8),
        sky_yaw: 0.45,
        stars: 0.43,
        exposure: 1.08,
        bloom: 0.138,
        seconds: u * 39.0,
        ..Default::default()
    };
    s.add("nyx", Vec3::new(2.0, 1.0, 0.0), 63.0, Vec3::new(0.014, -1.25, -0.06), 3.5);
    s.planet("cinder", Vec3::new(-2730.0, -3702.0, -4748.0), 3010.0, Vec3::new(0.15, -0.4 + u * 0.075, 0.65), Some(Vec3::new(0.59, 0.17, 0.056)), Some(Vec3::new(1.0, 0.72, 0.65)), 1.0);
    s
}

fn machariel(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(106.0, 23.0, 159.0).lerp(Vec3::new(-47.0, -19.0, 147.0), u), Vec3::new(7.0, 2.0, 2.0), 35.0, 0.14 - u * 0.15),
        sun: Vec3::new(-0.67, 0.35, 0.11),
        sunlight: Vec3::new(5.1, 3.74, 2.6),
        sun_glare: 0.55,
        ambient: Vec3::new(0.11, 0.14, 0.22),
        bounce: Vec3::new(0.115, 0.21, 0.37),
        fill_axis: Vec3::new(0.6, -0.4, 0.71),
        sky: "j01",
        sky_tint: Vec3::new(1.015, 1.18, 1.31),
        sky_yaw: 0.087,
        stars: 1.84,
        exposure: 1.07,
        bloom: 0.186,
        seconds: u * 46.0,
        ..Default::default()
    };
    s.add("machariel", Vec3::ZERO, 67.0, Vec3::new(0.05, 1.24, -0.37), 4.56);
    s.add("machariel", Vec3::new(-65.0 + 32.0 * u, -24.0, -81.0), 37.0, Vec3::new(0.13, 1.26, -0.41), 3.28);
    s.add("machariel", Vec3::new(-124.0 + 45.0 * u, 14.0, -139.0), 31.0, Vec3::new(0.17, 1.24, -0.53), 3.0);
    s.light(Vec3::new(-29.0, -8.0, 11.0), 47.0, Vec3::new(1.34, 0.45, 0.126));
    s.light(Vec3::new(21.0, 8.0, 25.0), 46.0, Vec3::new(0.31, 0.72, 1.44));
    s
}

fn triglavian(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-64.0, 42.0, 147.0).lerp(Vec3::new(84.0, 13.0, 146.0), u), Vec3::new(9.0, 1.0, 0.0), 39.0, -0.08 + u * 0.23),
        sun: Vec3::new(0.23, 0.036, -1.0),
        sunlight: Vec3::new(12.7, 1.98, 0.63),
        sun_glare: 0.89,
        disc: 0.158,
        spectral_type: "ember",
        ambient: Vec3::new(0.16, 0.226, 0.355),
        bounce: Vec3::new(0.215, 0.29, 0.46),
        fill_axis: Vec3::new(-0.35, 0.46, 0.86),
        sky: "m01",
        sky_tint: Vec3::new(0.89, 0.44, 0.34),
        sky_yaw: 0.373,
        stars: 0.78,
        sky_lift: Vec3::new(0.009, 0.002, 0.002),
        exposure: 1.06,
        bloom: 0.161,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.add("vigil", Vec3::new(-6.0, 2.0, 0.0), 59.0, Vec3::new(0.213, -1.19, 0.76), 5.64);
    s.light(Vec3::new(-17.0, 29.0, 22.0), 51.0, Vec3::new(1.09, 2.13, 3.97));
    s.add("tgc", Vec3::new(59.0 - 57.0 * u, -7.0, 53.0), 15.0, Vec3::new(-0.01, -1.35, 0.18), 5.24);
    s.light(Vec3::new(1.0, -3.0, 13.0), 45.0, Vec3::new(8.13, 0.195, 0.071));
    s
}

fn ragnarok(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-125.0, -9.0, 158.0).lerp(Vec3::new(31.0, 50.0, 141.0), u), Vec3::new(-7.0, 0.0, 0.0), 39.0, -0.09 + 0.25 * u),
        sun: Vec3::new(-0.87, 0.14, -0.32),
        sunlight: Vec3::new(8.25, 4.77, 2.47),
        sun_glare: 0.65,
        disc: 0.037,
        ambient: Vec3::new(0.261, 0.303, 0.394),
        bounce: Vec3::new(0.273, 0.417, 0.59),
        fill_axis: Vec3::new(0.26, 0.3, 0.89),
        sky: "m01",
        sky_tint: Vec3::new(0.89, 0.82, 0.81),
        sky_yaw: 0.602,
        stars: 1.42,
        exposure: 1.08,
        bloom: 0.126,
        seconds: u * 44.0,
        ..Default::default()
    };
    s.add("ragnarok", Vec3::new(1.0, 4.0, 5.0), 78.0, Vec3::new(0.036, 1.37, -0.24), 5.0);
    s.light(Vec3::new(-36.0, 28.0, 20.0), 48.0, Vec3::new(3.82, 1.71, 0.53));
    s.light(Vec3::new(36.0, 6.0, 22.0), 48.0, Vec3::new(0.38, 1.1, 2.86));
    s.add("mc1", Vec3::new(-48.0 + 61.0 * u, -16.0, 49.0), 11.0, Vec3::new(-0.08, 1.49, -0.23), 3.33);
    s.planet("gas", Vec3::new(3100.0, -2550.0, -4560.0), 2400.0, Vec3::new(0.11, 0.41 + u * 0.069, 0.63), Some(Vec3::new(0.62, 0.19, 0.048)), Some(Vec3::new(0.91, 0.5, 0.41)), 0.94);
    s
}

fn assembly_plant(u: f32) -> Scene {
    let t = u - 0.5;
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(38.0 * t, -13.0 + 9.0 * t, 218.0 - 22.0 * t), Vec3::new(8.0 * t, 0.0, 0.0), 34.0, -0.022 * t),
        sun: Vec3::new(0.42, 0.28, 0.96),
        sunlight: Vec3::new(1.64, 1.88, 2.48),
        sun_glare: 0.48,
        spectral_type: "white",
        ambient: Vec3::new(0.24, 0.37, 0.49),
        bounce: Vec3::new(0.228, 0.363, 0.48),
        fill_axis: Vec3::new(-0.52, 0.03, 0.96),
        sky: "c02",
        sky_tint: Vec3::new(0.88, 0.94, 1.04),
        sky_yaw: 0.16,
        stars: 0.55,
        sky_lift: Vec3::new(0.010, 0.014, 0.020),
        exposure: 1.02,
        bloom: 0.115,
        mist: Vec3::new(0.018, 0.024, 0.032),
        density: 0.00065,
        shadow_center: Vec3::new(-57.0, -13.0, 0.0),
        shadow_size: 109.0,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.planet("selene", Vec3::new(1340.0, -90.0, -4880.0), 1520.0, Vec3::new(0.06, -0.18 + u * 0.012, -0.34), None, Some(Vec3::new(0.92, 0.97, 1.05)), 1.05);
    s.planet("gas", Vec3::new(-2580.0, -240.0, -10300.0), 545.0, Vec3::new(0.14, 1.3 + 0.058 * u, 0.04), Some(Vec3::new(0.18, 0.16, 0.11)), Some(Vec3::new(1.00, 0.96, 0.84)), 1.15);
    s.add("jita", Vec3::new(-64.0, -7.0, 0.0), 85.0, Vec3::new(0.0, 1.56, 0.0), 3.10);
    s.add_ex("port1", Vec3::new(148.0, 10.0, -428.0), Vec3::splat(88.0), Vec3::new(0.17, 6.015, -0.05), 4.8, Vec3::new(0.92, 0.95, 0.96), false);
    s.light(Vec3::new(-34.0, 18.0, 12.0), 24.0, Vec3::new(0.18, 0.65, 0.95));
    s.light(Vec3::new(-79.0, 16.0, 9.0), 24.0, Vec3::new(0.15, 0.55, 0.82));
    s.light(Vec3::new(-45.0, 23.0, 15.0), 32.0, Vec3::new(0.24, 0.45, 0.68));
    traffic_at_jita(&mut s, u * 42.0);
    s
}

fn fortress(u: f32) -> Scene {
    let t = u - 0.5;
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-107.0 * t, -36.0 + 19.0 * t, 382.0 - 44.0 * t), Vec3::new(-2.0 + 4.0 * t, -11.0, 0.0), 38.0, -0.06 * t),
        sun: Vec3::new(0.53, -0.21, 0.96),
        sunlight: Vec3::new(3.92, 4.02, 4.36),
        sun_glare: 0.46,
        ambient: Vec3::new(0.166, 0.171, 0.21),
        bounce: Vec3::new(0.41, 0.426, 0.467),
        fill_axis: Vec3::new(-0.98, -0.17, -0.14),
        sky: "a01",
        sky_tint: Vec3::new(1.15, 1.61, 2.72),
        sky_yaw: 0.509,
        stars: 1.48,
        sky_lift: Vec3::new(0.0045, 0.0025, 0.002),
        exposure: 1.03,
        bloom: 0.106,
        seconds: 43.0 * u,
        shadow_size: 107.0,
        ..Default::default()
    };
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::new(0.0, 2.667, 0.0), 2.31);
    traffic_at_keep(&mut s, u * 42.0);
    s
}

fn undock(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(36.0, 20.0, 89.0).lerp(Vec3::new(12.0, 16.0, 65.0), u), Vec3::new(1.0, 15.0, 40.0).lerp(Vec3::new(8.0, 12.0, 47.0), u), 35.0, 0.06 - u * 0.1),
        sun: Vec3::new(-0.86, 0.49, 0.38),
        sunlight: Vec3::new(3.6, 4.44, 5.6),
        sun_glare: 0.57,
        spectral_type: "white",
        ambient: Vec3::new(0.29, 0.46, 0.64),
        bounce: Vec3::new(0.21, 0.31, 0.49),
        fill_axis: Vec3::new(0.53, -0.16, 0.92),
        sky: "c02",
        sky_tint: Vec3::new(0.95, 1.00, 1.08),
        sky_yaw: 0.40,
        stars: 0.72,
        sky_lift: Vec3::new(0.010, 0.014, 0.020),
        exposure: 1.08,
        bloom: 0.125,
        mist: Vec3::new(0.022, 0.032, 0.044),
        density: 0.00085,
        shadow_center: Vec3::new(9.0, 16.0, 45.0),
        shadow_size: 56.0,
        seconds: u * 41.0,
        ..Default::default()
    };
    s.add("jita", Vec3::ZERO, 84.0, Vec3::ZERO, 2.95);
    s.light(Vec3::new(7.3, 12.5, 36.0), 15.0, Vec3::new(0.18, 0.72, 1.10));
    s.light(Vec3::new(3.0, 16.0, 47.0), 11.0, Vec3::new(0.12, 0.48, 0.72));
    s.light(Vec3::new(-9.0, 22.0, 33.0), 16.0, Vec3::new(0.14, 0.55, 0.92));
    traffic_at_jita(&mut s, u * 41.0);
    s
}

fn flight_deck(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-49.0, -5.0, -113.0).lerp(Vec3::new(23.0, -25.0, -93.0), u), Vec3::new(6.0, -11.0, -23.0).lerp(Vec3::new(-4.0, -16.0, -29.0), u), 37.0, -0.066 + u * 0.16),
        sun: Vec3::new(-0.93, 0.245, -0.127),
        sunlight: Vec3::new(4.9, 4.22, 3.65),
        sun_glare: 0.51,
        ambient: Vec3::new(0.09, 0.158, 0.295),
        bounce: Vec3::new(0.162, 0.27, 0.48),
        fill_axis: Vec3::new(0.62, -0.34, -0.86),
        sky: "a04",
        sky_tint: Vec3::new(0.65, 0.63, 0.79),
        sky_yaw: 0.22,
        stars: 0.73,
        exposure: 1.06,
        bloom: 0.19,
        mist: Vec3::new(0.025, 0.04, 0.069),
        density: 0.00085,
        shadow_center: Vec3::new(0.0, -9.0, -13.0),
        shadow_size: 89.0,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::ZERO, 4.48);
    s.light(Vec3::new(12.0, -17.0, -33.0), 30.0, Vec3::new(3.3, 1.06, 0.31));
    s.light(Vec3::new(-15.0, -12.0, -36.0), 39.0, Vec3::new(0.27, 2.19, 4.46));
    s.light(Vec3::new(0.0, -25.0, -36.0), 31.0, Vec3::new(0.31, 1.23, 2.36));
    traffic_at_keep(&mut s, u * 43.0 + 35.0);
    s
}

fn convoy(u: f32) -> Scene {
    let mut s = Scene {
        sun: Vec3::new(-0.56, 0.69, -0.57),
        sunlight: Vec3::new(3.12, 3.92, 4.66),
        sun_glare: 0.72,
        spectral_type: "blue",
        ambient: Vec3::new(0.215, 0.316, 0.51),
        bounce: Vec3::new(0.265, 0.463, 0.74),
        fill_axis: Vec3::new(0.83, -0.13, 0.31),
        sky: "c02",
        sky_yaw: 0.16,
        stars: 1.05,
        sky_tint: Vec3::new(0.88, 0.94, 1.04),
        exposure: 1.08,
        bloom: 0.110,
        mist: Vec3::new(0.018, 0.026, 0.038),
        density: 0.00085,
        shadow_center: Vec3::new(19.0, 13.0, 58.0),
        shadow_size: 76.0,
        seconds: 41.0 * u,
        ..Default::default()
    };
    s.add("jita", Vec3::ZERO, 84.0, Vec3::ZERO, 2.75);
    s.planet("selene", Vec3::new(-3940.0, -1640.0, 1020.0), 2630.0, Vec3::new(-0.4, 1.06 + u * 0.032, 0.17), None, Some(Vec3::new(0.90, 0.94, 0.99)), 1.05);
    s.light(Vec3::new(7.3, 12.5, 36.0), 15.0, Vec3::new(0.18, 0.68, 1.08));
    s.light(Vec3::new(4.0, 18.0, 47.0), 16.0, Vec3::new(0.12, 0.48, 0.85));
    s.light(Vec3::new(21.0, 16.0, 33.0), 16.0, Vec3::new(0.95, 0.42, 0.18));
    traffic_at_jita(&mut s, 13.0 + 20.0 * u);
    if let Some(ship) = s.actors.iter().find(|a| a.mesh == "charon") {
        let heading = ship.world.transform_vector3(Vec3::Z).normalize_or_zero();
        let across = Vec3::Y.cross(heading).normalize_or_zero();
        let a = 0.27 + 1.37 * u;
        let center = ship.world.w_axis.truncate();
        let eye = center + (across * a.sin() + heading * a.cos()) * (12.1 - 4.7 * u) + Vec3::Y * (2.83 - 1.48 * u);
        s.camera = Viewpoint::new(eye, center + heading * (0.35 - u) + Vec3::Y * 0.39, 34.0, 0.064 - u * 0.15);
    }
    s
}

fn final_approach(u: f32) -> Scene {
    let mut s = Scene {
        sun: Vec3::new(0.94, 0.358, -0.118),
        sunlight: Vec3::new(4.03, 3.45, 2.91),
        sun_glare: 0.8,
        ambient: Vec3::new(0.15, 0.231, 0.378),
        bounce: Vec3::new(0.12, 0.23, 0.45),
        fill_axis: Vec3::new(-0.92, -0.18, -0.31),
        sky: "a03",
        sky_yaw: 0.18,
        stars: 1.15,
        sky_tint: Vec3::new(0.64, 0.62, 0.67),
        exposure: 1.01,
        bloom: 0.151,
        mist: Vec3::new(0.038, 0.055, 0.081),
        density: 0.00124,
        shadow_center: Vec3::new(-22.0, -18.0, -36.0),
        shadow_size: 87.0,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::ZERO, 3.18);
    s.light(Vec3::new(11.0, -17.0, -33.0), 28.0, Vec3::new(0.45, 1.52, 2.86));
    s.light(Vec3::new(-14.0, -16.0, -33.0), 17.0, Vec3::new(0.37, 1.73, 3.52));
    s.light(Vec3::new(-9.0, -23.0, -38.0), 23.0, Vec3::new(3.08, 1.15, 0.29));
    traffic_at_keep(&mut s, 61.0 + 28.58 * u);
    if let Some(ship) = s.actors.iter().find(|a| a.mesh == "charon" && a.world.w_axis.x < 0.0) {
        let center = ship.world.w_axis.truncate();
        let heading = ship.world.transform_vector3(Vec3::Z).normalize_or_zero();
        let across = Vec3::Y.cross(heading).normalize_or_zero();
        let a = -1.06 + 0.47 * u;
        let eye = center + (across * a.sin() - heading * a.cos()) * (9.16 - 0.48 * u) + Vec3::Y * (2.6 + 0.42 * u);
        s.camera = Viewpoint::new(eye, center + heading * (1.3 + u) + Vec3::Y * 0.69, 39.0, -0.12 + 0.16 * u);
    }
    s
}

fn yard(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-82.0, 49.0, 159.0).lerp(Vec3::new(58.0, 18.0, 137.0), u), Vec3::new(-8.0, -1.0, 18.0).lerp(Vec3::new(12.0, -2.0, 15.0), u), 40.0, 0.094 - 0.24 * u),
        sun: Vec3::new(-0.61, 0.39, -0.94),
        sunlight: Vec3::new(5.4, 3.3, 2.14),
        sun_glare: 1.13,
        disc: 0.039,
        ambient: Vec3::new(0.218, 0.34, 0.58),
        bounce: Vec3::new(0.144, 0.243, 0.442),
        fill_axis: Vec3::new(0.54, 0.13, 0.82),
        sky: "g02",
        sky_yaw: 0.32,
        stars: 1.16,
        sky_tint: Vec3::new(0.72, 0.72, 0.82),
        sky_lift: Vec3::new(0.003, 0.006, 0.012),
        exposure: 1.08,
        bloom: 0.16,
        mist: Vec3::new(0.048, 0.067, 0.113),
        density: 0.0014,
        shadow_center: Vec3::new(0.0, 0.0, 14.0),
        shadow_size: 119.0,
        seconds: 42.0 * u,
        ..Default::default()
    };
    s.add("port9", Vec3::ZERO, 93.0, Vec3::ZERO, 2.51);
    s.planet("tundra", Vec3::new(1230.0, -1170.0, -3070.0), 1680.0, Vec3::new(0.73, -0.97 + u * 0.078, 0.19), Some(Vec3::new(0.071, 0.155, 0.28)), Some(Vec3::new(0.58, 0.75, 0.95)), 1.11);
    s.light(Vec3::new(11.0, 5.0, 22.0), 30.0, Vec3::new(0.33, 2.11, 3.26));
    s.light(Vec3::new(-18.0, 0.0, 44.0), 39.0, Vec3::new(3.71, 0.92, 0.31));
    s.light(Vec3::new(0.0, 24.0, -6.0), 45.0, Vec3::new(0.41, 1.61, 3.44));
    traffic_at_yard(&mut s, 12.0 + u * 38.0);
    s
}

fn service(u: f32) -> Scene {
    fn ease(start: f32, end: f32, time: f32) -> f32 {
        let f = ((time - start) / (end - start)).clamp(0.0, 1.0);
        f * f * (3.0 - 2.0 * f)
    }

    let mut s = Scene {
        sun: Vec3::new(0.61, 0.73, -0.39),
        sunlight: Vec3::new(4.71, 3.65, 2.65),
        sun_glare: 0.67,
        ambient: Vec3::new(0.164, 0.255, 0.43),
        bounce: Vec3::new(0.21, 0.376, 0.48),
        fill_axis: Vec3::new(-0.6, -0.25, 0.84),
        sky: "c04",
        sky_yaw: 0.46,
        stars: 1.34,
        sky_tint: Vec3::new(0.9, 0.95, 1.17),
        exposure: 1.12,
        bloom: 0.139,
        mist: Vec3::new(0.042, 0.066, 0.095),
        density: 0.00281,
        shadow_center: Vec3::new(22.0, 6.0, 62.0),
        shadow_size: 29.0,
        seconds: 42.0 * u,
        ..Default::default()
    };
    s.add("port9", Vec3::ZERO, 93.0, Vec3::ZERO, 2.18);
    s.planet("gas", Vec3::new(-1860.0, -1240.0, -3620.0), 1880.0, Vec3::new(0.72, 0.33 + u * 0.035, 0.5), Some(Vec3::new(0.15, 0.097, 0.055)), Some(Vec3::new(0.78, 0.61, 0.51)), 0.86);
    s.light(Vec3::new(11.0, 5.0, 22.0), 32.0, Vec3::new(0.34, 1.98, 3.41));
    traffic_at_yard(&mut s, 9.0 + u * 40.0);

    let throttle = ease(0.76, 0.97, u);
    let departure = (u - 0.756).max(0.0);
    let run = departure * departure * 106.0;
    let berth = Mat4::from_translation(Vec3::new(26.0, 6.0, 69.0)) * Mat4::from_rotation_y(-1.23);
    let size = 4.2f32;
    let hold = berth * Mat4::from_translation(Vec3::new(0.0, 0.0, run)) * Mat4::from_scale(Vec3::splat(size));
    s.actors.push(Actor {
        mesh: "obelisk",
        world: hold,
        glow: 2.51,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle: 0.037 + 0.83 * throttle,
        bend: Vec3::ZERO,
    });
    for k in 0..3 {
        let kf = k as f32;
        let f = u - kf * 0.043;
        let start = 1.0 - ease(0.028, 0.226, f);
        let stop = ease(0.622, 0.884, f);
        let target_y = 0.197 - kf * 0.343;
        let sweep = ease(0.19, 0.63, f);
        let line = if k == 1 { 1.0 - sweep } else { sweep };
        let contact = hold.transform_point3(Vec3::new(0.712, target_y + 0.024 * (53.0 * f + 2.0 * kf).sin(), -0.164 + 0.623 * line));
        let p = Vec3::new(
            1.37 + 0.14 * kf + 0.27 * start + 0.67 * stop + 0.041 * (TAU * (f * 1.4 + 0.3 * kf)).sin(),
            target_y + 0.084 * kf + 0.122 * (6.0 * f + kf * 2.0).sin() + (1.0 - kf) * (0.36 * start + 0.45 * stop),
            -0.39 + line * 0.72 - 1.46 * start - 2.21 * stop + 0.067 * (f * TAU).cos(),
        );
        let drone = berth.transform_point3(p * size);
        let forward = (contact - drone).normalize_or_zero();
        let heading = euler_yxz(Vec3::new(
            -forward.y.clamp(-1.0, 1.0).asin(),
            forward.x.atan2(forward.z),
            0.19 * (7.0 * f + kf * 4.0).sin(),
        ));
        let length = 0.51f32;
        let craft = Mat4::from_translation(drone) * heading * Mat4::from_scale(Vec3::splat(length));
        s.actors.push(Actor {
            mesh: "welder",
            world: craft,
            glow: 2.3,
            colour: Vec3::ONE,
            casts: true,
            surface: None,
            throttle: 0.136 + 0.23 * (start + stop),
            bend: Vec3::ZERO,
        });
        let active = ease(0.181, 0.208, f) * (1.0 - ease(0.592, 0.63, f));
        let power = active * (0.84 + 0.16 * (TAU * (14.0 * f + kf * 0.33)).sin());
        s.beams.push(Beam::repair(
            drone + forward * (length * 0.56),
            contact,
            power,
            kf * 0.31,
        ));
        s.light(contact - forward * 0.26, 1.78, Vec3::new(0.42, 5.9, 8.29) * power);
    }
    let tender = berth
        * Mat4::from_translation(Vec3::new(4.8 + 0.53 * (4.0 * u).sin(), 2.7 + 0.18 * (8.0 * u).cos(), -5.81 + 1.34 * (3.0 * u).sin()))
        * Mat4::from_rotation_y(-0.48)
        * Mat4::from_scale(Vec3::splat(0.68));
    s.actors.push(Actor {
        mesh: "tender",
        world: tender,
        glow: 2.6,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle: 0.18,
        bend: Vec3::ZERO,
    });
    let angle = 0.859 + 1.06 * u;
    let radius = 19.44 - 3.3 * (u * PI).sin();
    let camera = berth.transform_point3(Vec3::new(angle.sin() * radius, 4.69 - 4.74 * u, angle.cos() * radius));
    let focus = berth.transform_point3(Vec3::new(1.94, 0.04, run * 0.65 - 0.15));
    s.camera = Viewpoint::new(camera, focus, 37.0, 0.083 - 0.151 * u);
    s
}
