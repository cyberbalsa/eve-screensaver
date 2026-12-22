pub mod black;
pub mod dds;
pub mod gr2;
pub mod sm_hi;
pub mod sof;

use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::settings::resolve_eve_cache_root;

/// Direct reader for an EVE Online client installation (`ResFiles` + `tq/resfileindex*.txt`).
pub struct EveInstall {
    pub res_files: PathBuf,
    index: HashMap<String, String>,
}

impl EveInstall {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let raw = path.as_ref();
        let root = resolve_eve_cache_root(raw).with_context(|| {
            format!(
                "Could not find a valid EVE Online installation at '{}'.\n\
                 Expected 'ResFiles' and 'tq/resfileindex.txt' (or inside 'SharedCache').",
                raw.display()
            )
        })?;
        let res_files = root.join("ResFiles");
        let mut index = HashMap::with_capacity(140_000);

        // Load main resource index (models, .black, .gr2, .dds, etc.)
        Self::load_index_file(&root.join("tq").join("resfileindex.txt"), &mut index)?;
        // Load Windows platform shader index (.sm_hi DX11/DX12 compiled shaders!)
        let win_idx = root.join("tq").join("resfileindex_Windows.txt");
        if win_idx.is_file() {
            Self::load_index_file(&win_idx, &mut index)?;
        }

        if index.is_empty() {
            bail!("EVE resource index is empty at '{}'", root.display());
        }

        Ok(Self {
            res_files,
            index,
        })
    }

    fn load_index_file(path: &Path, map: &mut HashMap<String, String>) -> Result<()> {
        let file = File::open(path)
            .with_context(|| format!("Failed to open EVE index '{}'", path.display()))?;
        let reader = BufReader::with_capacity(1 << 20, file);
        for line in reader.lines() {
            let line = line?;
            let mut parts = line.splitn(3, ',');
            if let (Some(res_path), Some(rel_hash)) = (parts.next(), parts.next()) {
                if !res_path.is_empty() && !rel_hash.is_empty() {
                    map.insert(res_path.to_ascii_lowercase(), rel_hash.to_string());
                }
            }
        }
        Ok(())
    }

    /// Normalize a resource path (`dx9/...` or `res:/dx9/...` or backslashes) to lowercase `res:/...`.
    pub fn normalize_res_path(path: &str) -> String {
        let clean = path.trim().replace('\\', "/").to_ascii_lowercase();
        if clean.starts_with("res:/") {
            clean
        } else if let Some(stripped) = clean.strip_prefix('/') {
            format!("res:/{stripped}")
        } else {
            format!("res:/{clean}")
        }
    }

    pub fn resolve_path(&self, res_path: &str) -> Option<PathBuf> {
        let key = Self::normalize_res_path(res_path);
        let rel = self.index.get(&key)?;
        let full = self.res_files.join(rel);
        if full.is_file() { Some(full) } else { None }
    }

    pub fn exists(&self, res_path: &str) -> bool {
        self.resolve_path(res_path).is_some()
    }

    pub fn read_bytes(&self, res_path: &str) -> Result<Vec<u8>> {
        let full = self
            .resolve_path(res_path)
            .with_context(|| format!("EVE resource not found in install: '{res_path}'"))?;
        fs::read(&full)
            .with_context(|| format!("Failed to read EVE resource '{res_path}' ({})", full.display()))
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }
}
