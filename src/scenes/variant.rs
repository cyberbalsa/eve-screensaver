//! Deterministic per-shot scene randomization: EVE Online SKINs, peer hull swaps,
//! and subtle nebula/sky-yaw variety.
//!
//! When `seed == 0`, scenes render in their canonical authored form (ideal for deterministic
//! `--capture` screenshots and regression checks). Any non-zero `seed` deterministically
//! varies ships, SKINs, and sky yaw consistently across every frame `u ∈ [0..1]` of the shot
//! so TAA motion vectors remain rock-solid and preloading knows the exact assets up front.

use crate::scenes::Scene;

/// Lightweight, deterministic SplitMix64 PRNG.
#[derive(Clone, Copy)]
pub struct SceneRng(u64);

impl SceneRng {
    pub fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let idx = (self.next_u64() as usize) % items.len();
        &items[idx]
    }
}

/// Verified EVE Online SKIN factions per empire/pirate group (every `.black` verified in EVE install).
const SKINS_AMARR: &[&str] = &[
    "amarrnavy",
    "sarum",
    "kador",
    "khanid",
    "tash-murkon",
    "amarrpolice",
    "amarrfirestorm",
    "blackfriday_2023_amarr",
];

const SKINS_CALDARI: &[&str] = &[
    "caldarinavy",
    "kaalakiota",
    "ishukone",
    "hyasyoda",
    "caldaripolice",
    "caldaristorm",
    "blackfriday_2023_caldari",
];

const SKINS_GALLENTE: &[&str] = &[
    "gallentenavy",
    "aliastra",
    "creodron",
    "duvolle",
    "gallentefirestorm",
    "blackfriday_2023_gallente",
];

const SKINS_MINMATAR: &[&str] = &[
    "minmatarnavy",
    "brutor",
    "krusual",
    "sebiestor",
    "justice",
    "minmatarpolice",
    "blackfriday_2023_minmatar",
];

const SKINS_ORE: &[&str] = &[
    "ewar_response_ore",
    "blackfriday_2021_ore",
    "community_2024_ore",
];

const SKINS_SOE: &[&str] = &[
    "blackfriday_2023_soe",
    "community_2024_soe",
    "ch19_soe",
];

const SKINS_TRIGLAVIAN: &[&str] = &[
    "blackfriday_2021_triglavian",
    "capsuleerday_25_triglavian",
    "community_2024_triglavian",
];

const SKINS_ANGEL: &[&str] = &[
    "blackfriday_2023_angel",
    "capsuleerday_25_angel",
    "community_2024_angel",
];

const SKINS_MORDU: &[&str] = &[
    "blackfriday_2023_mordu",
    "blackfriday_2021_mordu",
];

const SKINS_SANSHA: &[&str] = &[
    "blackfriday_2021_sansha",
    "community_2024_sansha",
];

const SKINS_BLOOD: &[&str] = &["blackfriday_bloodraider_2020"];

const SKINS_GURISTAS: &[&str] = &[
    "blackfriday_guristas_2020",
    "community_2024_guristas",
];

const SKINS_SERPENTIS: &[&str] = &["holiday_22_serpentis"];

const SKINS_CONCORD: &[&str] = &["concordmilitary", "blackop_2021_concord"];

/// All SKIN faction names used by the randomizer, exposed for `--test-all-hulls` validation.
pub fn all_skin_factions() -> &'static [&'static [&'static str]] {
    &[
        SKINS_AMARR,
        SKINS_CALDARI,
        SKINS_GALLENTE,
        SKINS_MINMATAR,
        SKINS_ORE,
        SKINS_SOE,
        SKINS_TRIGLAVIAN,
        SKINS_ANGEL,
        SKINS_MORDU,
        SKINS_SANSHA,
        SKINS_BLOOD,
        SKINS_GURISTAS,
        SKINS_SERPENTIS,
        SKINS_CONCORD,
    ]
}

fn is_landmark_structure(mesh: &str) -> bool {
    matches!(
        mesh,
        "jita"
            | "keepstar"
            | "fortizar"
            | "astrahus"
            | "tatara"
            | "athanor"
            | "port1"
            | "port9"
            | "as7"
            | "gate_amarr"
            | "gate_caldari"
            | "gate_gallente"
            | "gate_minmatar"
            | "gate_trig"
            | "rock_l"
            | "rock_m"
            | "crystal_l"
            | "sphere"
    )
}

/// Same-faction peer hull swaps that keep silhouette scale, role, and lore coherent.
fn peer_hulls(mesh: &str) -> Option<&'static [&'static str]> {
    Some(match mesh {
        // Amarr subcaps & capitals
        "ab2" | "apocalypse" | "armageddon" => &["ab2", "apocalypse", "armageddon"],
        "omen" => &["omen", "harbinger"],
        "af1" | "punisher" => &["af1", "punisher"],
        // Caldari subcaps
        "raven" | "rokh" | "scorpion" => &["raven", "rokh", "scorpion"],
        "cc3" | "moa" => &["cc3", "moa", "caldari"],
        "escort1" | "merlin" => &["escort1", "merlin"],
        // Gallente subcaps
        "megathron" | "dominix" | "hyperion" => &["megathron", "dominix", "hyperion"],
        "gc3" | "thorax" => &["gc3", "thorax", "brutix"],
        "incursus" => &["incursus", "astero"],
        // Minmatar subcaps
        "tempest" | "typhoon" | "maelstrom" => &["tempest", "typhoon", "maelstrom"],
        "mc1" | "rupture" => &["mc1", "rupture", "hurricane"],
        "rifter" => &["rifter", "mc1"],
        // Freighters & industrial traffic
        "charon" | "obelisk" | "providence" | "fenrir" => &["charon", "obelisk", "providence", "fenrir"],
        "barge" | "hulk" => &["barge", "hulk"],
        // Carriers
        "archon" | "chimera" | "thanatos" | "nidhoggur" => {
            &["archon", "chimera", "thanatos", "nidhoggur"]
        }
        // Triglavian cruisers/destroyers
        "tgc" | "drekavac" => &["tgc", "drekavac"],
        "kikimora" | "damavik" => &["kikimora", "damavik"],
        // Angel subcaps
        "cynabal" | "dramiel" => &["cynabal", "dramiel"],
        _ => return None,
    })
}

/// Maps a ship key to its lore-authentic EVE SKIN pool.
fn skin_pool_for(mesh: &str) -> Option<&'static [&'static str]> {
    Some(match mesh {
        "avatar" | "aeon" | "archon" | "revelation" | "ab2" | "apocalypse" | "armageddon"
        | "harbinger" | "omen" | "af1" | "punisher" | "providence" => SKINS_AMARR,

        "leviathan" | "wyvern" | "chimera" | "phoenix" | "raven" | "rokh" | "scorpion"
        | "caldari" | "cc3" | "moa" | "escort1" | "merlin" | "charon" | "barge" => SKINS_CALDARI,

        "erebus" | "nyx" | "thanatos" | "moros" | "megathron" | "dominix" | "hyperion"
        | "brutix" | "gc3" | "thorax" | "incursus" | "obelisk" => SKINS_GALLENTE,

        "ragnarok" | "hel" | "nidhoggur" | "naglfar" | "tempest" | "typhoon" | "maelstrom"
        | "hurricane" | "mc1" | "rupture" | "rifter" | "fenrir" => SKINS_MINMATAR,

        "rorqual" | "orca" | "hulk" | "venture" | "tender" | "welder" => SKINS_ORE,
        "nestor" | "stratios" | "astero" => SKINS_SOE,
        "zirnitra" | "vigil" | "drekavac" | "tgc" | "kikimora" | "damavik" => SKINS_TRIGLAVIAN,
        "azariel" | "sarathiel" | "machariel" | "cynabal" | "dramiel" => SKINS_ANGEL,
        "barghest" | "orthrus" | "garmur" => SKINS_MORDU,
        "nightmare" => SKINS_SANSHA,
        "bhaalgorn" | "ashimmu" => SKINS_BLOOD,
        "rattlesnake" | "gila" => SKINS_GURISTAS,
        "vindicator" | "vigilant" => SKINS_SERPENTIS,
        "marshal" | "enforcer" | "pacifier" => SKINS_CONCORD,
        _ => return None,
    })
}

/// Same-region sister nebulae for gentle backdrop variety on open-space scenes.
fn region_sky_pool(sky: &'static str) -> Option<&'static [&'static str]> {
    Some(match sky {
        "a01" | "a03" | "a05" | "a07" | "a10" | "a13" | "a15" => {
            &["a01", "a03", "a05", "a07", "a10", "a13", "a15"]
        }
        "c01" | "c03" | "c04" | "c05" | "c06" | "c09" | "c12" | "c16" => {
            &["c01", "c03", "c04", "c05", "c06", "c09", "c12", "c16"]
        }
        "g01" | "g02" | "g03" | "g05" | "g08" | "g10" => &["g01", "g02", "g03", "g05", "g08", "g10"],
        "m01" | "m03" | "m06" | "m09" | "m12" => &["m01", "m03", "m06", "m09", "m12"],
        "j01" | "j02" => &["j01", "j02"],
        _ => return None,
    })
}

/// Applies deterministic per-shot randomization (SKINs, peer hull swaps, subtle sky variation)
/// to an already-built `Scene`. Does nothing when `seed == 0`.
pub fn apply_scene_variant(scene: &mut Scene, shot_idx: usize, seed: u64) {
    if seed == 0 {
        return;
    }

    let base_seed = seed ^ ((shot_idx as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let mut env_rng = SceneRng::new(base_seed);

    // 1. Subtle sky yaw shift (±0.28 rad) and occasional sister nebula in open-space scenes
    //    (preserve Jita's iconic `c02` The Forge sky and Pochven/special skies)
    let yaw_delta = (env_rng.next_f32() - 0.5) * 0.56;
    scene.sky_yaw = (scene.sky_yaw + yaw_delta).rem_euclid(1.0);
    if scene.sky != "c02" && env_rng.next_f32() < 0.35 {
        if let Some(pool) = region_sky_pool(scene.sky) {
            scene.sky = *env_rng.pick(pool);
        }
    }

    // 2. Per-actor deterministic hull peer swap + EVE SKIN selection
    //    Actor 0 in ship-hero scenes keeps a higher chance of its signature hull (~65%),
    //    while escorts, wingmen, and traffic ships mix more freely (~55% peer swap, ~60% SKIN).
    for (idx, actor) in scene.actors.iter_mut().enumerate() {
        if actor.surface.is_some() || is_landmark_structure(actor.mesh) {
            continue;
        }
        let mut rng = SceneRng::new(
            base_seed ^ ((idx as u64).wrapping_add(1).wrapping_mul(0x94D0_49BB_1331_11EB)),
        );

        let is_primary_hero = idx == 0;
        // Never swap a tracked freighter ("charon" in convoy/final_approach) or hero titans/dreads;
        // only swap eligible subcap/freighter/carrier peer classes.
        let swap_chance = if is_primary_hero { 0.30 } else { 0.50 };
        let keep_charon_tracked = matches!(shot_idx, 20 | 21) && actor.mesh == "charon";
        if !keep_charon_tracked && rng.next_f32() < swap_chance {
            if let Some(peers) = peer_hulls(actor.mesh) {
                actor.mesh = *rng.pick(peers);
            }
        }

        // Apply a real EVE Online SKIN (~55% chance on hero, ~65% on fleet/traffic ships)
        let skin_chance = if is_primary_hero { 0.55 } else { 0.65 };
        if rng.next_f32() < skin_chance {
            if let Some(skins) = skin_pool_for(actor.mesh) {
                actor.skin = Some(*rng.pick(skins));
            }
        }
    }
}
