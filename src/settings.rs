use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const DURATIONS: [u32; 4] = [24, 40, 60, 90];
pub const RATES: [u32; 6] = [30, 50, 60, 100, 120, 0];
pub const QUALITY_NAMES: [&str; 3] = ["Balanced", "Native", "Supersampled"];
pub const PLAYLIST_NAMES: [&str; 4] = ["New Eden", "Station traffic", "Capital & Fleet", "Custom"];

pub const SCENE_COUNT: usize = 24;

// Curated presentation order for all 24 EVE Online scenes (0..24)
pub const PLAYLIST_NEW_EDEN: &[usize] = &[
    7, 8, 20, 2, 16, 12, 19, 9, 23, 17, 11, 18, 10, 14, 22, 1, 13, 21, 15, 4, 0, 3, 5, 6,
];

// 10 station docking, undocking, yard & ORE drone service scenes
pub const PLAYLIST_STATION_TRAFFIC: &[usize] = &[20, 23, 21, 7, 18, 17, 19, 22, 16, 8];

// 14 capital ships, titans, supercarriers, and patrol scenes
pub const PLAYLIST_CAPITAL_FLEET: &[usize] = &[9, 10, 12, 15, 13, 14, 11, 0, 1, 2, 3, 4, 5, 6];

pub fn playlist_collection(index: usize) -> &'static [usize] {
    match index {
        1 => PLAYLIST_STATION_TRAFFIC,
        2 => PLAYLIST_CAPITAL_FLEET,
        _ => PLAYLIST_NEW_EDEN,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub eve_path: String,
    pub collection: usize,
    pub selected: Option<Vec<usize>>,
    pub length: u32,
    pub rate: u32,
    pub quality: usize,
    pub independent: bool,
    pub shuffle: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            eve_path: detect_eve_install().unwrap_or_else(|| r"E:\EVE".to_string()),
            collection: 0,
            selected: None,
            length: 40,
            rate: 60,
            quality: 1,
            independent: true,
            shuffle: false,
        }
    }
}

impl Settings {
    pub fn folder() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("EveScreensaver")
    }

    pub fn file_path() -> PathBuf {
        Self::folder().join("settings.json")
    }

    pub fn validate(mut self) -> Self {
        if let Some(ref mut sel) = self.selected {
            let mut seen = [false; SCENE_COUNT];
            sel.retain(|&i| {
                if i < SCENE_COUNT && !seen[i] {
                    seen[i] = true;
                    true
                } else {
                    false
                }
            });
            if sel.is_empty() {
                self.selected = None;
            }
        }
        if self.collection == 3 && self.selected.is_none() {
            self.collection = 0;
        } else if self.collection > 3 {
            self.collection = 0;
        }
        if !DURATIONS.contains(&self.length) {
            self.length = 40;
        }
        if !RATES.contains(&self.rate) {
            self.rate = 60;
        }
        if self.quality >= QUALITY_NAMES.len() {
            self.quality = 1;
        }
        if self.eve_path.trim().is_empty() {
            self.eve_path = detect_eve_install().unwrap_or_else(|| r"E:\EVE".to_string());
        }
        self
    }

    pub fn order(&self) -> Vec<usize> {
        let mut list = if self.collection == 3 {
            self.selected
                .clone()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| PLAYLIST_NEW_EDEN.to_vec())
        } else {
            playlist_collection(self.collection).to_vec()
        };
        if self.shuffle && list.len() > 1 {
            use rand::seq::SliceRandom;
            let mut rng = rand::thread_rng();
            list.shuffle(&mut rng);
        }
        list
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        if let Ok(text) = fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<Settings>(&text) {
                return parsed.validate();
            }
        }
        Self::default().validate()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let dir = Self::folder();
        fs::create_dir_all(&dir)?;
        let validated = self.clone().validate();
        let json = serde_json::to_string_pretty(&validated)?;
        let tmp = dir.join("settings.json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, Self::file_path())?;
        Ok(())
    }
}

/// Checks if a directory (or its `SharedCache` subdirectory) is a valid EVE Online installation.
pub fn resolve_eve_cache_root(path: &Path) -> Option<PathBuf> {
    let candidates = [
        path.to_path_buf(),
        path.join("SharedCache"),
        path.parent().map(|p| p.to_path_buf()).unwrap_or_default(),
    ];
    for c in candidates {
        if c.as_os_str().is_empty() {
            continue;
        }
        if c.join("ResFiles").is_dir() && c.join("tq").join("resfileindex.txt").is_file() {
            return Some(c);
        }
    }
    None
}

/// Auto-detects a local EVE Online SharedCache installation on common Windows paths.
pub fn detect_eve_install() -> Option<String> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from(r"E:\EVE"),
        PathBuf::from(r"C:\EVE"),
        PathBuf::from(r"D:\EVE"),
        PathBuf::from(r"C:\EVE\SharedCache"),
        PathBuf::from(r"D:\EVE\SharedCache"),
        PathBuf::from(r"E:\EVE\SharedCache"),
        PathBuf::from(r"C:\ProgramData\CCP\EVE\SharedCache"),
        PathBuf::from(r"C:\Program Files (x86)\Steam\steamapps\common\Eve Online\SharedCache"),
        PathBuf::from(r"C:\Program Files\EVE\SharedCache"),
    ];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("CCP").join("EVE").join("SharedCache"));
    }
    for c in candidates {
        if let Some(found) = resolve_eve_cache_root(&c) {
            return Some(found.to_string_lossy().into_owned());
        }
    }
    None
}
