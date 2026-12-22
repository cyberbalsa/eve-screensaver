use anyhow::{Result, bail};
use std::collections::HashMap;

/// Parsed CCP Trinity `.sm_hi` (version 15) compiled DX11 shader container.
#[derive(Debug)]
pub struct SmHiFile {
    pub options: Vec<ShaderOption>,
    pub permutations: Vec<PermutationEntry>,
    pub raw: Vec<u8>,
    pub pool_base: usize,
    pub pool_size: usize,
}

#[derive(Debug, Clone)]
pub struct ShaderOption {
    pub name: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct PermutationEntry {
    pub index: u32,
    pub offset: usize,
    pub size: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ExtractedMainPass {
    pub vs_dxbc: Vec<u8>,
    pub ps_dxbc: Vec<u8>,
    /// Map of CB0 parameter name -> float4 register index (0..N)
    pub cb0_params: HashMap<String, usize>,
    /// Map of texture name -> `tN` register slot
    pub textures: HashMap<String, u32>,
    /// Map of sampler name -> `sN` register slot
    pub samplers: HashMap<String, u32>,
}

fn read_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

fn read_zstr(b: &[u8], pool_base: usize, pool_size: usize, off: usize) -> Option<String> {
    if off >= pool_size {
        return None;
    }
    let start = pool_base + off;
    let max_end = (pool_base + pool_size).min(b.len());
    let mut end = start;
    while end < max_end && b[end] != 0 {
        end += 1;
    }
    Some(String::from_utf8_lossy(&b[start..end]).into_owned())
}

impl SmHiFile {
    pub fn parse(raw: Vec<u8>) -> Result<Self> {
        if raw.len() < 48 {
            bail!("Truncated .sm_hi file");
        }
        let ver = read_u32(&raw, 0);
        if ver != 15 {
            bail!("Unsupported .sm_hi version {ver} (expected 15)");
        }
        let pool_base = 44usize;
        let pool_size = read_u32(&raw, 40) as usize;
        let mut p = pool_base + pool_size;
        if p >= raw.len() {
            bail!("Invalid .sm_hi pool_size={pool_size}");
        }

        let opt_count = raw[p] as usize;
        p += 1;
        let mut options = Vec::with_capacity(opt_count);
        for _ in 0..opt_count {
            if p + 11 > raw.len() {
                bail!("Truncated .sm_hi options");
            }
            let name_off = read_u32(&raw, p) as usize;
            p += 10; // name_off(4) + flags/meta(6)
            let val_count = raw[p] as usize;
            p += 1;
            let mut values = Vec::with_capacity(val_count);
            for _ in 0..val_count {
                let v_off = read_u32(&raw, p) as usize;
                p += 4;
                values.push(read_zstr(&raw, pool_base, pool_size, v_off).unwrap_or_default());
            }
            options.push(ShaderOption {
                name: read_zstr(&raw, pool_base, pool_size, name_off).unwrap_or_default(),
                values,
            });
        }

        if p + 4 > raw.len() {
            bail!("Truncated .sm_hi permutation table");
        }
        let perm_count = read_u32(&raw, p) as usize;
        p += 4;
        let mut permutations = Vec::with_capacity(perm_count);
        for _ in 0..perm_count {
            if p + 12 > raw.len() {
                bail!("Truncated .sm_hi permutation entry");
            }
            let index = read_u32(&raw, p);
            let offset = read_u32(&raw, p + 4) as usize;
            let size = read_u32(&raw, p + 8) as usize;
            p += 12;
            permutations.push(PermutationEntry {
                index,
                offset,
                size,
            });
        }

        Ok(Self {
            options,
            permutations,
            raw,
            pool_base,
            pool_size,
        })
    }

    /// Computes the permutation index for a set of option overrides (defaulting every option to value 0).
    pub fn find_permutation(&self, overrides: &[(&str, &str)]) -> Option<PermutationEntry> {
        // EVE encodes permutation index in mixed-radix order across `options` (option 0 = LSB or MSB;
        // let's check both by verifying DXBC bindings, and notice option 0 = BINDLESS_RENDERING has
        // identical perm 0 and perm 1 in quadv5, meaning MSB/LSB is easy to match!).
        // Wait: in our quadv5 dump:
        //   perm0 @ 0xB6C51 (size 0x914), perm1 @ 0xB6C51 (same!), perm2 @ 0xB7565 (size 0x948)!
        // Let's verify option ordering directly: option 0 = BINDLESS_RENDERING (2), last = BLEND_MODE (5).
        // When `overrides` is empty, index is always 0.
        if overrides.is_empty() {
            return self.permutations.first().copied();
        }
        // Compute mixed-radix index where options[last] is LSB or options[0] is LSB:
        // Wait: if perm0 == perm1 (identical offset!) and BLEND_MODE has 5 values at the end,
        // let's check which option changes between perm0 and perm2 -> options[0] is LSB (stride 1),
        // OR options[last] is LSB? In quadv5, perm0==perm1 (BINDLESS_DISABLED vs ENABLED or V5_DEBUG?),
        // actually let's match exact permutation cleanly by checking VS input layout for instancing!
        let mut idx_msb = 0usize;
        for opt in &self.options {
            let val = overrides
                .iter()
                .find(|(k, _)| *k == opt.name)
                .and_then(|(_, v)| opt.values.iter().position(|x| x == v))
                .unwrap_or(0);
            idx_msb = idx_msb * opt.values.len().max(1) + val;
        }
        let mut idx_lsb = 0usize;
        let mut stride = 1usize;
        for opt in &self.options {
            let val = overrides
                .iter()
                .find(|(k, _)| *k == opt.name)
                .and_then(|(_, v)| opt.values.iter().position(|x| x == v))
                .unwrap_or(0);
            idx_lsb += val * stride;
            stride *= opt.values.len().max(1);
        }
        // Prefer the candidate whose VS matches instanced vs non-instanced requirement
        let want_instanced = overrides
            .iter()
            .any(|(k, v)| *k == "SPACE_OBJECT_INSTANCED_ATTACHMENT" && *v == "SOIA_ENABLED");
        for cand in [idx_lsb, idx_msb] {
            if let Some(entry) = self.permutations.iter().find(|e| e.index as usize == cand) {
                if let Ok(pass) = self.extract_main_pass(*entry) {
                    let is_inst = dxbc_has_semantic(&pass.vs_dxbc, b"TEXCOORD", 8);
                    if is_inst == want_instanced {
                        return Some(*entry);
                    }
                }
            }
        }
        // Fallback: scan all permutations to find a non-bindless Main pass matching instanced flag
        for entry in &self.permutations {
            if let Ok(pass) = self.extract_main_pass(*entry) {
                let is_inst = dxbc_has_semantic(&pass.vs_dxbc, b"TEXCOORD", 8);
                if is_inst == want_instanced && pass.textures.contains_key("AlbedoMap") {
                    return Some(*entry);
                }
            }
        }
        self.permutations.first().copied()
    }

    /// Extracts the `Main` technique's VS + PS DXBC blobs and named CB0 / Texture / Sampler bindings.
    pub fn extract_main_pass(&self, entry: PermutationEntry) -> Result<ExtractedMainPass> {
        let start = entry.offset;
        let end = (start + entry.size).min(self.raw.len());
        if start + 16 > end {
            bail!("Invalid permutation slice");
        }
        let slice = &self.raw[start..end];

        // Find the "Main" technique header inside this permutation slice:
        // byte 0: tech_count, byte 1..5: first tech name offset (almost always "Main")
        let mut main_pos = None;
        for off in 1..slice.len().saturating_sub(16) {
            let str_off = read_u32(slice, off) as usize;
            if let Some(s) = read_zstr(&self.raw, self.pool_base, self.pool_size, str_off) {
                if s == "Main" {
                    main_pos = Some(off);
                    break;
                }
            }
        }
        let main_off = main_pos.ok_or_else(|| anyhow::anyhow!("No 'Main' technique in .sm_hi"))?;

        // Find the next technique boundary ("Depth", "Picking", "Shadow", or end)
        let mut tech_end = slice.len();
        for off in (main_off + 20)..slice.len().saturating_sub(8) {
            let str_off = read_u32(slice, off) as usize;
            if let Some(s) = read_zstr(&self.raw, self.pool_base, self.pool_size, str_off) {
                if matches!(s.as_str(), "Depth" | "Picking" | "Shadow" | "DynamicLightShadow") {
                    tech_end = off;
                    break;
                }
            }
        }

        // Locate the VS and PS DXBC blobs referenced within [main_off .. tech_end]
        let mut vs_dxbc = None;
        let mut ps_dxbc = None;
        let mut ps_meta_start = main_off;

        for off in (main_off + 4)..tech_end.saturating_sub(8) {
            let blob_off = read_u32(slice, off) as usize;
            let blob_sz = read_u32(slice, off - 4) as usize;
            if blob_sz >= 64
                && blob_off + blob_sz <= self.pool_size
                && self.pool_base + blob_off + 4 <= self.raw.len()
                && &self.raw[self.pool_base + blob_off..self.pool_base + blob_off + 4] == b"DXBC"
            {
                let dxbc = &self.raw[self.pool_base + blob_off..self.pool_base + blob_off + blob_sz];
                if let Some(stype) = dxbc_shader_type(dxbc) {
                    if stype == 1 && vs_dxbc.is_none() {
                        vs_dxbc = Some(dxbc.to_vec());
                    } else if stype == 0 && ps_dxbc.is_none() {
                        ps_dxbc = Some(dxbc.to_vec());
                        ps_meta_start = off + 4;
                    }
                }
            }
        }

        let vs_dxbc = vs_dxbc.ok_or_else(|| anyhow::anyhow!("Missing VS DXBC in Main pass"))?;
        let ps_dxbc = ps_dxbc.ok_or_else(|| anyhow::anyhow!("Missing PS DXBC in Main pass"))?;

        // Parse CB0 parameters and Texture / Sampler bindings from the PS stage descriptor!
        // Look at the exact binary records we verified in quadv5.sm_hi perm0:
        //   CB0 param records (20 bytes each): [u32 name_off] [u32 default_pool_off] [u16 elem_count] [u16 reg_offset_in_floats?] ...
        //   Texture records (12 bytes each):   [u8 slot] [u8 pad] [u32 name_off] ...
        // Let's parse them directly and cleanly by locating the parameter/texture blocks inside [ps_meta_start .. tech_end]!
        let (cb0_params, textures, samplers) =
            parse_ps_bindings(&self.raw, self.pool_base, self.pool_size, &slice[ps_meta_start..tech_end]);

        Ok(ExtractedMainPass {
            vs_dxbc,
            ps_dxbc,
            cb0_params,
            textures,
            samplers,
        })
    }
}

/// Returns `Some(0)` for Pixel Shader, `Some(1)` for Vertex Shader by reading the DXBC `SHEX`/`SHDR` header.
pub fn dxbc_shader_type(dxbc: &[u8]) -> Option<u16> {
    if dxbc.len() < 36 || &dxbc[..4] != b"DXBC" {
        return None;
    }
    let chunk_count = read_u32(dxbc, 28) as usize;
    for c in 0..chunk_count {
        let co = read_u32(dxbc, 32 + c * 4) as usize;
        if co + 12 > dxbc.len() {
            continue;
        }
        let fcc = &dxbc[co..co + 4];
        if fcc == b"SHEX" || fcc == b"SHDR" {
            let ver = read_u32(dxbc, co + 8);
            return Some(((ver >> 16) & 0xFFFF) as u16);
        }
    }
    None
}

/// Checks if a DXBC blob's `ISGN` (input signature) declares a given semantic name + index.
pub fn dxbc_has_semantic(dxbc: &[u8], semantic: &[u8], index: u32) -> bool {
    if dxbc.len() < 36 || &dxbc[..4] != b"DXBC" {
        return false;
    }
    let chunk_count = read_u32(dxbc, 28) as usize;
    for c in 0..chunk_count {
        let co = read_u32(dxbc, 32 + c * 4) as usize;
        if co + 16 > dxbc.len() {
            continue;
        }
        if &dxbc[co..co + 4] == b"ISGN" {
            let base = co + 8;
            let count = read_u32(dxbc, base) as usize;
            for i in 0..count {
                let e = base + 8 + i * 24;
                if e + 24 > dxbc.len() {
                    break;
                }
                let name_off = base + read_u32(dxbc, e) as usize;
                let sem_idx = read_u32(dxbc, e + 4);
                if sem_idx == index && name_off + semantic.len() < dxbc.len() {
                    let s = &dxbc[name_off..name_off + semantic.len()];
                    let term = dxbc[name_off + semantic.len()];
                    if s.eq_ignore_ascii_case(semantic) && term == 0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Extracts named CB0 parameter register indices, texture slots, and sampler slots from the PS stage metadata.
fn parse_ps_bindings(
    raw: &[u8],
    pool_base: usize,
    pool_size: usize,
    stage_tail: &[u8],
) -> (HashMap<String, usize>, HashMap<String, u32>, HashMap<String, u32>) {
    let mut cb0 = HashMap::new();
    let mut textures = HashMap::new();
    let mut samplers = HashMap::new();

    // Scan string references in the PS stage metadata.
    // In Trinity .sm_hi v15:
    //  - CB0 parameters appear in exact register order (each 20 bytes apart: `u32 name_off`, then
    //    `u32 float_offset_in_cb0`, `u32 float_count`, ...).
    //  - Textures appear in exact slot order (each 12 bytes apart: `u8 slot_idx`, `u8 ...`, `u32 name_off`
    //    or `u32 name_off` preceded by `u8 slot`).
    let mut found_strings: Vec<(usize, String)> = Vec::new();
    let mut off = 0usize;
    while off + 4 <= stage_tail.len() {
        let v = read_u32(stage_tail, off) as usize;
        if v < pool_size {
            let at_start = v == 0
                || raw[pool_base + v - 1] == 0
                || !raw[pool_base + v - 1].is_ascii_alphanumeric();
            if at_start {
                if let Some(s) = read_zstr(raw, pool_base, pool_size, v) {
                    if s.len() >= 4
                        && s.as_bytes()[0].is_ascii_alphabetic()
                        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    {
                        found_strings.push((off, s));
                        off += 4;
                        continue;
                    }
                }
            }
        }
        off += 1;
    }

    // Separate into CB0 params (spaced 20 bytes apart) vs Textures (12 bytes apart) vs Samplers
    let mut param_names: Vec<(usize, String)> = Vec::new();
    let mut tex_names: Vec<(usize, String)> = Vec::new();

    for (pos, name) in found_strings {
        if name.ends_with("Sampler") {
            let slot = if pos >= 2 { stage_tail[pos - 2] as u32 } else { samplers.len() as u32 };
            samplers.entry(name).or_insert(slot);
        } else if name.ends_with("Map")
            || name.contains("EnvMap")
            || name.contains("ShadowMap")
            || name.contains("SSAOMap")
        {
            tex_names.push((pos, name));
        } else if !name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
            param_names.push((pos, name));
        }
    }

    // For CB0 parameters (20-byte records): pos+4 is the u16 byte offset inside CB0 (multiple of 16)!
    for (idx, (pos, name)) in param_names.iter().enumerate() {
        let mut reg = idx;
        if *pos + 6 <= stage_tail.len() {
            let byte_off = u16::from_le_bytes([stage_tail[*pos + 4], stage_tail[*pos + 5]]) as usize;
            if byte_off % 16 == 0 && byte_off < 1024 {
                reg = byte_off / 16;
            }
        }
        cb0.entry(name.clone()).or_insert(reg);
    }

    // For Texture bindings (12-byte records): in helpericons:
    //   0BCC: 02 00 [AD 0A 00 00] ... -> register index is at pos - 1 (00 for DiffuseMap, 01 for DepthMap)!
    for (idx, (pos, name)) in tex_names.iter().enumerate() {
        let slot = if *pos >= 1 && (stage_tail[*pos - 1] as usize) < 24 {
            stage_tail[*pos - 1] as u32
        } else {
            idx as u32
        };
        textures.entry(name.clone()).or_insert(slot);
    }

    (cb0, textures, samplers)
}
