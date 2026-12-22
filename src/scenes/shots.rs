use crate::scenes::{Shot, battles, capitals, patrols, stations};

/// Registry of all 54 EVE Online scenes, organized by category across:
/// - `stations.rs`: Stations, Citadels, Stargates, Trade Hubs & Drydocks (15 scenes)
/// - `battles.rs`: Fleet Battles & Skirmishes (14 scenes)
/// - `capitals.rs`: Titans, Supercarriers, Dreadnoughts & Fleet Operations (12 scenes)
/// - `patrols.rs`: Patrols, Convoys, Exploration & Deep-Space Vistas (13 scenes)
pub const SHOTS: &[Shot] = &[
    // 00..23: Original 24 scenes (preserved indices for playlist compatibility)
    Shot { name: "Golden hour", region: "Amarr space", build: patrols::sovereign },
    Shot { name: "Bastion", region: "Amarr station", build: stations::citadel },
    Shot { name: "Solar tide", region: "The inner system", build: patrols::corona },
    Shot { name: "Burning sky", region: "Caldari patrol", build: patrols::approach },
    Shot { name: "Undercurrent", region: "Gallente patrol", build: patrols::green_wing },
    Shot { name: "Night watch", region: "Minmatar patrol", build: patrols::outrider },
    Shot { name: "Red shift", region: "The outer system", build: patrols::redshift },
    Shot { name: "Trade winds", region: "Jita IV – Moon 4", build: stations::jita },
    Shot { name: "Sanctuary", region: "Upwell Keepstar", build: stations::keepstar },
    Shot { name: "Apotheosis", region: "Amarr", build: capitals::avatar },
    Shot { name: "Silent running", region: "The Forge", build: capitals::leviathan },
    Shot { name: "Survey", region: "Sisters of EVE", build: patrols::stratios },
    Shot { name: "Lagrange", region: "Gallente space", build: capitals::nyx },
    Shot { name: "The long dark", region: "Angel Cartel", build: patrols::machariel },
    Shot { name: "Convergence", region: "Pochven", build: patrols::triglavian },
    Shot { name: "Ember sea", region: "Minmatar space", build: capitals::ragnarok },
    Shot { name: "Moon four", region: "Jita IV • Caldari Navy", build: stations::assembly_plant },
    Shot { name: "Two towers", region: "Upwell Keepstar", build: stations::fortress },
    Shot { name: "Departure window", region: "Jita IV • Main undock", build: stations::undock },
    Shot { name: "In formation", region: "Keepstar • Flight deck", build: stations::flight_deck },
    Shot { name: "Convoy", region: "Jita IV • Charon departure", build: stations::convoy },
    Shot { name: "Final approach", region: "Upwell Keepstar • Inbound", build: stations::final_approach },
    Shot { name: "The yards", region: "Caldari construction yard", build: stations::yard },
    Shot { name: "Service call", region: "Obelisk • ORE drones", build: stations::service },
    // 24..37: 14 Fleet Battles & Skirmishes
    Shot { name: "Judgment Day", region: "Bleak Lands • Amarr–Minmatar", build: battles::judgment_day },
    Shot { name: "Shattered Throne", region: "B-R5RB • Titan Doomsday", build: battles::shattered_throne },
    Shot { name: "Dreadbomb", region: "Delve • Keepstar Siege", build: battles::dreadbomb },
    Shot { name: "Railgun Alley", region: "Black Rise • Caldari–Gallente", build: battles::railgun_alley },
    Shot { name: "Triangle of Fire", region: "Pochven • Triglavian Ambush", build: battles::triangle_of_fire },
    Shot { name: "Swarming Skies", region: "Fountain • Supercarrier Clash", build: battles::swarming_skies },
    Shot { name: "Bastion Stand", region: "Molden Heath • Marauder Stand", build: battles::bastion_stand },
    Shot { name: "Gate Camp", region: "Rancer • Lowsec Ambush", build: battles::gate_camp },
    Shot { name: "Blood Harvest", region: "Delve • Blood Raider Raid", build: battles::blood_harvest },
    Shot { name: "Incursion", region: "Domain • Sansha's Nation", build: battles::incursion },
    Shot { name: "Echoes of Anoikis", region: "J-Space • Shattered Wormhole", build: battles::echoes_of_anoikis },
    Shot { name: "Missile Storm", region: "Venal • Guristas Ambush", build: battles::missile_storm },
    Shot { name: "Retribution", region: "Uedama • CONCORD Response", build: battles::retribution },
    Shot { name: "Broadside", region: "Syndicate • Serpentis vs Mordu", build: battles::broadside },
    // 38..53: 16 Capital Operations, Stations & Deep-Space Vistas
    Shot { name: "Cynosural", region: "Nullsec • Titan Bridge", build: capitals::cynosural },
    Shot { name: "Moon Fracture", region: "Metropolis • Rorqual Belt", build: capitals::moon_fracture },
    Shot { name: "Stargate Transit", region: "The Forge • Jump Gate", build: stations::stargate_transit },
    Shot { name: "Fortizar Foundry", region: "Perimeter • Upwell Citadel", build: stations::fortizar_foundry },
    Shot { name: "The Glass Spire", region: "Amarr Prime • Honor Guard", build: capitals::the_glass_spire },
    Shot { name: "Iron Fleet", region: "Lonetrek • Caldari Navy Review", build: capitals::iron_fleet },
    Shot { name: "Vertical Rust", region: "Heimatar • Minmatar Drydock", build: capitals::vertical_rust },
    Shot { name: "Emerald Tide", region: "Essence • Gallente Sovereign", build: capitals::emerald_tide },
    Shot { name: "Ring Skimmer", region: "Placid • Gas Giant Horizon", build: patrols::ring_skimmer },
    Shot { name: "Thera Rift", region: "Thera • Wormhole Anomaly", build: patrols::thera_rift },
    Shot { name: "Night Market", region: "Jita IV • Nocturnal Approach", build: stations::night_market },
    Shot { name: "Skyward Shield", region: "Genesis • Upwell Bastion", build: capitals::skyward_shield },
    Shot { name: "Legion Patrol", region: "Pure Blind • Mordu's Legion", build: patrols::legion_patrol },
    Shot { name: "Drydock Overhaul", region: "Sinq Laison • Capital Repair", build: stations::drydock_overhaul },
    Shot { name: "Silent Convoy", region: "Aridia • Deep-Space Hauler", build: patrols::silent_convoy },
    Shot { name: "Pochven Pilgrimage", region: "Krai Perun • Triglavian Conduit", build: capitals::pochven_pilgrimage },
];

const _: () = assert!(SHOTS.len() == crate::settings::SCENE_COUNT);
