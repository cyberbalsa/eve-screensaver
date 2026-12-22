use anyhow::{Result, bail};
use half::f16;

/// Decoded mesh from an EVE Online Granny2 (`.gr2`) file.
#[derive(Debug, Clone)]
pub struct Gr2Mesh {
    pub positions: Vec<[f32; 3]>,
    /// EVE packed spherical tangent frame (UNorm `[0, 1]^4`), passed directly to EVE's real `.sm_hi` VS!
    pub tangents: Vec<[f32; 4]>,
    /// Geometric normal (decoded from spherical tangent or read from `Normal` attribute)
    pub normals: Vec<[f32; 3]>,
    pub uv0: Vec<[f32; 2]>,
    pub uv1: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Per-material-group `(start_index, index_count, material_index)`
    pub groups: Vec<(u32, u32, u32)>,
}

const MAGIC_32LE_V7: [u8; 16] = [
    0x29, 0xDE, 0x6C, 0xC0, 0xBA, 0xA4, 0x53, 0x2B, 0x25, 0xF5, 0xB7, 0xA5, 0xF6, 0x66, 0xE2, 0xEE,
];
const MAGIC_64LE_V7: [u8; 16] = [
    0xE5, 0x9B, 0x49, 0x5E, 0x6F, 0x63, 0x1F, 0x14, 0x1E, 0x13, 0xEB, 0xA9, 0x90, 0xBE, 0xED, 0xC4,
];
const MAGIC_32LE_V6: [u8; 16] = [
    0xB8, 0x67, 0xB0, 0xCA, 0xF8, 0x6D, 0xB1, 0x0F, 0x84, 0x72, 0x8C, 0x7E, 0x5E, 0x19, 0x00, 0x1E,
];

#[inline]
fn r_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
}
#[inline]
fn r_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
#[inline]
fn r_i32(b: &[u8], o: usize) -> i32 {
    i32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
#[inline]
fn r_u64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}
#[inline]
fn r_f32(b: &[u8], o: usize) -> f32 {
    f32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

#[derive(Clone, Copy)]
struct SectionHeader {
    compression: u32,
    data_offset: usize,
    data_size: usize,
    expanded_size: usize,
    first_16bit: usize,
    first_8bit: usize,
    relocations_offset: usize,
    relocations_count: usize,
}

/// Parses an EVE `.gr2` file and extracts its primary high-LOD mesh (mesh 0).
pub fn parse_gr2(data: &[u8]) -> Result<Gr2Mesh> {
    if data.len() < 128 {
        bail!("Truncated GR2 file");
    }
    let magic: [u8; 16] = data[0..16].try_into().unwrap();
    let is_64 = if magic == MAGIC_64LE_V7 {
        true
    } else if magic == MAGIC_32LE_V7 || magic == MAGIC_32LE_V6 {
        false
    } else {
        bail!("Unknown GR2 magic {:02X?}", magic);
    };
    let ptr_size: usize = if is_64 { 8 } else { 4 };

    let version = r_u32(data, 32);
    if version != 6 && version != 7 {
        bail!("Unsupported GR2 version {version}");
    }
    let sections_offset = 32 + r_u32(data, 44) as usize;
    let section_count = r_u32(data, 48) as usize;
    let root_type_sec = r_u32(data, 52) as usize;
    let root_type_off = r_u32(data, 56) as usize;
    let root_obj_sec = r_u32(data, 60) as usize;
    let root_obj_off = r_u32(data, 64) as usize;

    let mut sec_headers = Vec::with_capacity(section_count);
    for i in 0..section_count {
        let o = sections_offset + i * 44;
        if o + 44 > data.len() {
            bail!("Truncated GR2 section table");
        }
        sec_headers.push(SectionHeader {
            compression: r_u32(data, o),
            data_offset: r_u32(data, o + 4) as usize,
            data_size: r_u32(data, o + 8) as usize,
            expanded_size: r_u32(data, o + 12) as usize,
            first_16bit: r_u32(data, o + 20) as usize,
            first_8bit: r_u32(data, o + 24) as usize,
            relocations_offset: r_u32(data, o + 28) as usize,
            relocations_count: r_u32(data, o + 32) as usize,
        });
    }

    // Decompress all sections into one contiguous virtual address space (`arena`)!
    let mut sec_bases = Vec::with_capacity(section_count);
    let mut total_size = 16usize; // reserve offset 0 as NULL
    for sh in &sec_headers {
        sec_bases.push(total_size);
        total_size += (sh.expanded_size + 15) & !15;
    }
    let mut arena = vec![0u8; total_size];

    for (i, sh) in sec_headers.iter().enumerate() {
        if sh.expanded_size == 0 {
            continue;
        }
        let base = sec_bases[i];
        let src = &data[sh.data_offset..sh.data_offset + sh.data_size];
        let dst = &mut arena[base..base + sh.expanded_size];
        match sh.compression {
            0 => {
                let n = src.len().min(dst.len());
                dst[..n].copy_from_slice(&src[..n]);
            }
            2 => {
                oodle1::decompress(src, dst, sh.first_16bit, sh.first_8bit)?;
            }
            4 => {
                bitknit2::decompress(src, dst)?;
            }
            other => bail!("Unsupported GR2 compression type {other}"),
        }
    }

    // Apply section relocations (each 12 bytes: u32 local_off, u32 target_sec, u32 target_off)
    // In Granny2 v7 with bit 31 of header flags (0x8000_0000) or BitKnit2 magic at relO+4,
    // the relocation buffer is prefixed by u32 comp_len and BitKnit2-compressed!
    let header_flags = r_u32(data, 68);
    let compressed_relocs = (header_flags & 0x8000_0000) != 0;
    for (i, sh) in sec_headers.iter().enumerate() {
        if sh.relocations_count == 0 {
            continue;
        }
        let raw_len = sh.relocations_count * 12;
        let decomp_buf: Vec<u8>;
        let rel_bytes: &[u8] = if compressed_relocs
            && sh.relocations_offset + 6 <= data.len()
            && data[sh.relocations_offset + 4] == 0xB1
            && data[sh.relocations_offset + 5] == 0x75
        {
            let comp_len = r_u32(data, sh.relocations_offset) as usize;
            let comp_start = sh.relocations_offset + 4;
            let comp_end = (comp_start + comp_len).min(data.len());
            let mut out = vec![0u8; raw_len];
            bitknit2::decompress(&data[comp_start..comp_end], &mut out)?;
            decomp_buf = out;
            &decomp_buf
        } else {
            let end = (sh.relocations_offset + raw_len).min(data.len());
            &data[sh.relocations_offset..end]
        };

        let base = sec_bases[i];
        let mut ro = 0usize;
        for _ in 0..sh.relocations_count {
            if ro + 12 > rel_bytes.len() {
                break;
            }
            let local_off = r_u32(rel_bytes, ro) as usize;
            let target_sec = r_u32(rel_bytes, ro + 4) as usize;
            let target_off = r_u32(rel_bytes, ro + 8) as usize;
            ro += 12;
            if target_sec >= section_count {
                continue;
            }
            let target_va = (sec_bases[target_sec] + target_off) as u64;
            let patch_pos = base + local_off;
            if patch_pos + ptr_size <= arena.len() {
                if is_64 {
                    arena[patch_pos..patch_pos + 8].copy_from_slice(&target_va.to_le_bytes());
                } else {
                    arena[patch_pos..patch_pos + 4]
                        .copy_from_slice(&(target_va as u32).to_le_bytes());
                }
            }
        }
    }

    let root_type_va = sec_bases[root_type_sec] + root_type_off;
    let root_obj_va = sec_bases[root_obj_sec] + root_obj_off;

    let reader = ArenaReader {
        buf: &arena,
        is_64,
        ptr_size,
    };

    let root_fields = reader.read_struct_def(root_type_va);
    let meshes_ref = reader
        .get_array_of_refs(&root_fields, root_obj_va, "Meshes")
        .ok_or_else(|| anyhow::anyhow!("GR2 has no Meshes array"))?;
    if meshes_ref.is_empty() {
        bail!("GR2 Meshes array is empty");
    }

    let (mesh_type_va, mesh_obj_va) = meshes_ref[0];
    let mesh_fields = reader.read_struct_def(mesh_type_va);

    let (vd_type_va, vd_obj_va) = reader
        .get_ref(&mesh_fields, mesh_obj_va, "PrimaryVertexData")
        .ok_or_else(|| anyhow::anyhow!("GR2 mesh missing PrimaryVertexData"))?;
    let vd_fields = reader.read_struct_def(vd_type_va);

    let (vert_type_va, vert_count, vert_data_va) = reader
        .get_variant_array(&vd_fields, vd_obj_va, "Vertices")
        .ok_or_else(|| anyhow::anyhow!("GR2 PrimaryVertexData missing Vertices"))?;
    let vert_members = reader.read_struct_def(vert_type_va);
    let vert_stride: usize = vert_members.iter().map(|m| m.byte_size).sum();

    let mut positions = vec![[0.0f32; 3]; vert_count];
    let mut tangents = vec![[0.5f32, 0.75, 0.5, 0.75]; vert_count];
    let mut normals = vec![[0.0f32, 1.0, 0.0]; vert_count];
    let mut uv0 = vec![[0.0f32; 2]; vert_count];
    let mut uv1 = vec![[0.0f32; 2]; vert_count];
    let mut has_normal = false;
    let mut has_tangent = false;
    let mut has_uv1 = false;

    for i in 0..vert_count {
        let base = vert_data_va + i * vert_stride;
        if base + vert_stride > arena.len() {
            break;
        }
        for m in &vert_members {
            let p = base + m.offset;
            match m.name.as_str() {
                "Position" => {
                    let vals = read_member_floats(&arena, p, m);
                    if vals.len() >= 3 {
                        positions[i] = [vals[0], vals[1], vals[2]];
                    }
                }
                "Normal" => {
                    let vals = read_member_floats(&arena, p, m);
                    if vals.len() >= 3 {
                        normals[i] = [vals[0], vals[1], vals[2]];
                        has_normal = true;
                    }
                }
                "Tangent" => {
                    let vals = read_member_floats(&arena, p, m);
                    if vals.len() >= 4 {
                        tangents[i] = [vals[0], vals[1], vals[2], vals[3]];
                        has_tangent = true;
                    }
                }
                "TextureCoordinates0" => {
                    let vals = read_member_floats(&arena, p, m);
                    if vals.len() >= 2 {
                        uv0[i] = [vals[0], vals[1]];
                    }
                }
                "TextureCoordinates1" => {
                    let vals = read_member_floats(&arena, p, m);
                    if vals.len() >= 2 {
                        uv1[i] = [vals[0], vals[1]];
                        has_uv1 = true;
                    }
                }
                _ => {}
            }
        }
    }

    if !has_uv1 {
        uv1.copy_from_slice(&uv0);
    }

    if !has_normal && has_tangent {
        for i in 0..vert_count {
            normals[i] = decode_eve_tangent_normal(tangents[i]);
        }
    } else if has_normal && !has_tangent {
        for i in 0..vert_count {
            tangents[i] = encode_eve_tangent_from_normal(normals[i]);
        }
    }

    let mut indices = Vec::new();
    let mut groups = Vec::new();
    if let Some((topo_type_va, topo_obj_va)) =
        reader.get_ref(&mesh_fields, mesh_obj_va, "PrimaryTopology")
    {
        let topo_fields = reader.read_struct_def(topo_type_va);
        if let Some((cnt, va)) = reader.get_prim_array(&topo_fields, topo_obj_va, "Indices") {
            indices.reserve(cnt);
            for k in 0..cnt {
                indices.push(r_u32(&arena, va + k * 4));
            }
        } else if let Some((cnt, va)) =
            reader.get_prim_array(&topo_fields, topo_obj_va, "Indices16")
        {
            indices.reserve(cnt);
            for k in 0..cnt {
                indices.push(r_u16(&arena, va + k * 2) as u32);
            }
        }

        if let Some((grp_type_va, cnt, va)) =
            reader.get_struct_array(&topo_fields, topo_obj_va, "Groups")
        {
            let grp_members = reader.read_struct_def(grp_type_va);
            let grp_stride: usize = grp_members.iter().map(|m| m.byte_size).sum();
            for k in 0..cnt {
                let g = va + k * grp_stride;
                let mat = reader.get_i32(&grp_members, g, "MaterialIndex").unwrap_or(k as i32) as u32;
                let first_tri = reader.get_i32(&grp_members, g, "TriFirst").unwrap_or(0) as u32;
                let tri_count = reader.get_i32(&grp_members, g, "TriCount").unwrap_or(0) as u32;
                groups.push((first_tri * 3, tri_count * 3, mat));
            }
        }
    }

    if groups.is_empty() && !indices.is_empty() {
        groups.push((0, indices.len() as u32, 0));
    }

    Ok(Gr2Mesh {
        positions,
        tangents,
        normals,
        uv0,
        uv1,
        indices,
        groups,
    })
}

pub fn decode_eve_tangent_normal(t: [f32; 4]) -> [f32; 3] {
    fn axis(lon: f32, pol: f32) -> [f32; 3] {
        let theta = (lon - 0.5) * std::f32::consts::TAU;
        let phi = (pol - 0.5) * std::f32::consts::TAU;
        let r = phi.sin().abs();
        [theta.cos() * r, theta.sin() * r, phi.cos()]
    }
    let a = axis(t[0], t[1]);
    let b = axis(t[2], t[3]);
    let sign = if t[1] > 0.5 && t[3] > 0.5 { 1.0 } else { -1.0 };
    let cx = (a[1] * b[2] - a[2] * b[1]) * sign;
    let cy = (a[2] * b[0] - a[0] * b[2]) * sign;
    let cz = (a[0] * b[1] - a[1] * b[0]) * sign;
    let len = (cx * cx + cy * cy + cz * cz).sqrt().max(1e-6);
    [cx / len, cy / len, cz / len]
}

fn encode_eve_tangent_from_normal(n: [f32; 3]) -> [f32; 4] {
    let n = glam::Vec3::from(n).normalize_or_zero();
    let up = if n.y.abs() < 0.99 { glam::Vec3::Y } else { glam::Vec3::X };
    let t = up.cross(n).normalize_or_zero();
    let b = n.cross(t).normalize_or_zero();
    fn pack(v: glam::Vec3) -> (f32, f32) {
        let phi = v.z.clamp(-1.0, 1.0).acos();
        let theta = v.y.atan2(v.x);
        (
            (theta / std::f32::consts::TAU + 0.5).clamp(0.0, 1.0),
            (phi / std::f32::consts::TAU + 0.5).clamp(0.0, 1.0),
        )
    }
    let (u0, v0) = pack(t);
    let (u1, v1) = pack(b);
    [u0, v0, u1, v1]
}

// ============================================================================
// Granny2 Type Reflection & Arena Reader
// ============================================================================

#[derive(Clone, Debug)]
struct MemberDef {
    mtype: u32,
    name: String,
    ref_type_va: usize,
    array_width: usize,
    offset: usize,
    byte_size: usize,
}

struct ArenaReader<'a> {
    buf: &'a [u8],
    is_64: bool,
    ptr_size: usize,
}

impl<'a> ArenaReader<'a> {
    fn read_ptr(&self, va: usize) -> usize {
        if va + self.ptr_size > self.buf.len() {
            return 0;
        }
        if self.is_64 {
            r_u64(self.buf, va) as usize
        } else {
            r_u32(self.buf, va) as usize
        }
    }

    fn read_cstr(&self, va: usize) -> String {
        if va == 0 || va >= self.buf.len() {
            return String::new();
        }
        let end = self.buf[va..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| va + p)
            .unwrap_or(self.buf.len());
        String::from_utf8_lossy(&self.buf[va..end]).into_owned()
    }

    fn member_element_size(&self, mtype: u32, ref_type_va: usize) -> usize {
        match mtype {
            1 => self
                .read_struct_def(ref_type_va)
                .iter()
                .map(|m| m.byte_size)
                .sum(),
            2 | 8 => self.ptr_size,
            3 | 4 => 4 + self.ptr_size,
            5 => self.ptr_size * 2,
            7 => self.ptr_size + 4 + self.ptr_size,
            9 => 4 * 17,
            10 | 18 | 19 | 20 => 4,
            11 | 12 | 13 | 14 => 1,
            15 | 16 | 17 | 21 | 22 => 2,
            _ => 0,
        }
    }

    fn read_struct_def(&self, mut va: usize) -> Vec<MemberDef> {
        let mut out = Vec::new();
        if va == 0 {
            return out;
        }
        let def_stride = if self.is_64 { 44 } else { 32 };
        let mut field_offset = 0usize;
        for _ in 0..256 {
            if va + def_stride > self.buf.len() {
                break;
            }
            let mtype = r_u32(self.buf, va);
            if mtype == 0 {
                break;
            }
            let (name_va, ref_type_va, array_width) = if self.is_64 {
                // In 64-bit Granny2 v7, GrannyDataTypeDefinition is packed to 44 bytes:
                //  0: u32 Type
                //  4: u64 Name (unaligned at offset 4!) OR wait: check alignment!
                // Wait: in Granny2 64-bit on-disk format:
                //  0: u32 Type (4), 4: u64 Name (8), 12: u64 ReferenceType (8), 20: i32 ArrayWidth (4), 24: i32 Extra[3] (12), 36: u64 Ignored (8) = 44 bytes!
                let nva = r_u64(self.buf, va + 4) as usize;
                let rva = r_u64(self.buf, va + 12) as usize;
                let aw = r_i32(self.buf, va + 20).max(1) as usize;
                va += 44;
                (nva, rva, aw)
            } else {
                let nva = r_u32(self.buf, va + 4) as usize;
                let rva = r_u32(self.buf, va + 8) as usize;
                let aw = r_i32(self.buf, va + 12).max(1) as usize;
                va += 32;
                (nva, rva, aw)
            };
            let elem_sz = self.member_element_size(mtype, ref_type_va);
            let byte_size = elem_sz * array_width;
            out.push(MemberDef {
                mtype,
                name: self.read_cstr(name_va),
                ref_type_va,
                array_width,
                offset: field_offset,
                byte_size,
            });
            field_offset += byte_size;
        }
        out
    }

    fn get_ref(&self, members: &[MemberDef], obj_va: usize, name: &str) -> Option<(usize, usize)> {
        let m = members.iter().find(|m| m.name == name)?;
        let ptr = self.read_ptr(obj_va + m.offset);
        if ptr == 0 { None } else { Some((m.ref_type_va, ptr)) }
    }

    fn get_array_of_refs(
        &self,
        members: &[MemberDef],
        obj_va: usize,
        name: &str,
    ) -> Option<Vec<(usize, usize)>> {
        let m = members.iter().find(|m| m.name == name)?;
        let count = r_i32(self.buf, obj_va + m.offset).max(0) as usize;
        let arr_va = self.read_ptr(obj_va + m.offset + 4);
        if count == 0 || arr_va == 0 {
            return Some(Vec::new());
        }
        let mut res = Vec::with_capacity(count);
        for i in 0..count {
            let p = self.read_ptr(arr_va + i * self.ptr_size);
            if p != 0 {
                res.push((m.ref_type_va, p));
            }
        }
        Some(res)
    }

    fn get_variant_array(
        &self,
        members: &[MemberDef],
        obj_va: usize,
        name: &str,
    ) -> Option<(usize, usize, usize)> {
        let m = members.iter().find(|m| m.name == name)?;
        let type_va = self.read_ptr(obj_va + m.offset);
        let count = r_i32(self.buf, obj_va + m.offset + self.ptr_size).max(0) as usize;
        let data_va = self.read_ptr(obj_va + m.offset + self.ptr_size + 4);
        if type_va == 0 || data_va == 0 {
            return None;
        }
        Some((type_va, count, data_va))
    }

    fn get_prim_array(&self, members: &[MemberDef], obj_va: usize, name: &str) -> Option<(usize, usize)> {
        let m = members.iter().find(|m| m.name == name)?;
        let count = r_i32(self.buf, obj_va + m.offset).max(0) as usize;
        let data_va = self.read_ptr(obj_va + m.offset + 4);
        if count == 0 || data_va == 0 {
            return None;
        }
        Some((count, data_va))
    }

    fn get_struct_array(
        &self,
        members: &[MemberDef],
        obj_va: usize,
        name: &str,
    ) -> Option<(usize, usize, usize)> {
        let m = members.iter().find(|m| m.name == name)?;
        let count = r_i32(self.buf, obj_va + m.offset).max(0) as usize;
        let data_va = self.read_ptr(obj_va + m.offset + 4);
        if count == 0 || data_va == 0 {
            return None;
        }
        Some((m.ref_type_va, count, data_va))
    }

    fn get_i32(&self, members: &[MemberDef], obj_va: usize, name: &str) -> Option<i32> {
        let m = members.iter().find(|m| m.name == name)?;
        Some(r_i32(self.buf, obj_va + m.offset))
    }
}

fn read_member_floats(buf: &[u8], pos: usize, m: &MemberDef) -> Vec<f32> {
    let mut vals = Vec::with_capacity(m.array_width);
    for k in 0..m.array_width {
        let v = match m.mtype {
            10 => r_f32(buf, pos + k * 4),
            21 | 22 => f16::from_bits(r_u16(buf, pos + k * 2)).to_f32(),
            12 => buf[pos + k] as f32,
            14 => buf[pos + k] as f32 / 255.0,
            11 => (buf[pos + k] as i8) as f32,
            13 => ((buf[pos + k] as i8) as f32 / 127.0).clamp(-1.0, 1.0),
            16 => r_u16(buf, pos + k * 2) as f32,
            17 => r_u16(buf, pos + k * 2) as f32 / 65535.0,
            15 => (r_u16(buf, pos + k * 2) as i16) as f32,
            _ => 0.0,
        };
        vals.push(v);
    }
    vals
}

// ============================================================================
// Exact Granny2 Oodle1 (`comp=2`) Pure-Rust Decompressor
// ============================================================================
mod oodle1 {
    use anyhow::{Result, bail};

    #[derive(Clone, Copy)]
    struct FragmentHeader {
        value1: u32,
        value2: u32,
        size_count: [u8; 4],
    }

    impl FragmentHeader {
        fn read(s: &[u8]) -> Self {
            Self {
                value1: u32::from_le_bytes(s[0..4].try_into().unwrap()),
                value2: u32::from_le_bytes(s[4..8].try_into().unwrap()),
                size_count: [s[8], s[9], s[10], s[11]],
            }
        }
        fn decoded_value_max(&self) -> usize {
            (self.value1 & 0x1FF) as usize
        }
        fn backref_value_max(&self) -> usize {
            (self.value1 >> 9) as usize
        }
        fn decoded_count(&self) -> usize {
            (self.value2 & 0x1FF) as usize
        }
        fn highbit_count(&self) -> usize {
            (self.value2 >> 19) as usize
        }
    }

    struct Context<'a> {
        numer: u32,
        denom: u32,
        next_denom: u32,
        stream: &'a [u8],
        pos: usize,
    }

    impl<'a> Context<'a> {
        fn new(stream: &'a [u8]) -> Self {
            let b0 = stream.first().copied().unwrap_or(0) as u32;
            Self {
                numer: b0 >> 1,
                denom: 0x80,
                next_denom: 0,
                stream,
                pos: 0,
            }
        }

        #[inline]
        fn decode(&mut self, max: u16) -> u16 {
            while self.denom <= 0x80_0000 {
                self.numer <<= 8;
                let s0 = self.stream.get(self.pos).copied().unwrap_or(0) as u32;
                let s1 = self.stream.get(self.pos + 1).copied().unwrap_or(0) as u32;
                self.numer |= (s0 << 7) & 0x80;
                self.numer |= (s1 >> 1) & 0x7F;
                self.pos += 1;
                self.denom <<= 8;
            }
            self.next_denom = self.denom / max as u32;
            (self.numer / self.next_denom).min(max as u32 - 1) as u16
        }

        #[inline]
        fn commit(&mut self, max: u16, val: u16, err: u16) -> u16 {
            self.numer -= self.next_denom * val as u32;
            if (val as u32 + err as u32) < (max as u32) {
                self.denom = self.next_denom * err as u32;
            } else {
                self.denom -= self.next_denom * val as u32;
            }
            val
        }

        #[inline]
        fn decode_commit(&mut self, max: u16) -> u16 {
            let v = self.decode(max);
            self.commit(max, v, 1)
        }
    }

    struct Window {
        count_cap: usize,
        ranges: Vec<u16>,
        values: Vec<u16>,
        weights: Vec<u16>,
        total: u32,
        increase: u32,
        increase_cap: u32,
        range_rebuild: u32,
        weight_rebuild: u32,
    }

    impl Window {
        fn new(max_value: usize, count_cap: usize) -> Self {
            let mv = max_value as u32;
            let weight_rebuild = 256u32.max((32 * mv).min(15160));
            let increase_cap = if mv <= 64 {
                128
            } else {
                (2 * mv).min((weight_rebuild >> 1).saturating_sub(32))
            };
            Self {
                count_cap: count_cap + 1,
                ranges: vec![0, 0x4000],
                values: vec![0],
                weights: vec![4],
                total: 4,
                increase: 4,
                increase_cap,
                range_rebuild: 8,
                weight_rebuild,
            }
        }

        fn rebuild_ranges(&mut self) {
            self.ranges.resize(self.weights.len() + 1, 0);
            let range_weight = (0x20000u32 / self.total.max(1)) as u16;
            let mut start = 0u16;
            for i in 0..self.weights.len() {
                self.ranges[i] = start;
                start = start.wrapping_add(((self.weights[i] as u32 * range_weight as u32) / 8) as u16);
            }
            let last = self.ranges.len() - 1;
            self.ranges[last] = 0x4000;

            if self.increase > (self.increase_cap >> 1) {
                self.range_rebuild = self.total + self.increase_cap;
            } else {
                self.increase <<= 1;
                self.range_rebuild = self.total + self.increase;
            }
        }

        fn rebuild_weights(&mut self) {
            let mut total = 0u32;
            for w in &mut self.weights {
                *w >>= 1;
                total += *w as u32;
            }
            self.total = total;

            let mut i = 1usize;
            while i < self.weights.len() {
                while i < self.weights.len() && self.weights[i] == 0 {
                    let last = self.weights.len() - 1;
                    self.weights[i] = self.weights[last];
                    self.values[i] = self.values[last];
                    self.weights.pop();
                    self.values.pop();
                }
                i += 1;
            }

            if self.weights.len() > 1 {
                let mut max_i = 1usize;
                for j in 2..self.weights.len() {
                    if self.weights[j] > self.weights[max_i] {
                        max_i = j;
                    }
                }
                let last = self.weights.len() - 1;
                self.weights.swap(max_i, last);
                self.values.swap(max_i, last);
            }

            if self.weights.len() < self.count_cap && self.weights[0] == 0 {
                self.weights[0] = 1;
                self.total += 1;
            }
        }

        fn decode(&mut self, ctx: &mut Context) -> (Option<usize>, u16) {
            if self.total >= self.range_rebuild {
                if self.range_rebuild >= self.weight_rebuild {
                    self.rebuild_weights();
                }
                self.rebuild_ranges();
            }

            let val = ctx.decode(0x4000);
            // upper_bound on ranges[0 .. ranges.len() - 1]
            let ub = self.ranges[..self.ranges.len() - 1].partition_point(|&r| r <= val);
            let range_idx = ub.saturating_sub(1);
            ctx.commit(0x4000, self.ranges[range_idx], self.ranges[range_idx + 1] - self.ranges[range_idx]);

            self.weights[range_idx] += 1;
            self.total += 1;

            if range_idx > 0 {
                return (None, self.values[range_idx]);
            }

            if self.weights.len() >= self.ranges.len() && ctx.decode_commit(2) == 1 {
                let extra = (self.weights.len() - self.ranges.len() + 1) as u16;
                let idx = self.ranges.len() + ctx.decode_commit(extra) as usize - 1;
                self.weights[idx] += 2;
                self.total += 2;
                return (None, self.values[idx]);
            }

            self.values.push(0);
            self.weights.push(2);
            self.total += 2;

            if self.weights.len() >= self.count_cap {
                self.total -= self.weights[0] as u32;
                self.weights[0] = 0;
            }

            (Some(self.values.len() - 1), 0)
        }
    }

    struct Dict {
        decoded_size: usize,
        backref_size: usize,
        decoded_value_max: usize,
        backref_value_max: usize,
        lowbit_value_max: usize,
        lowbit_window: Window,
        highbit_window: Window,
        midbit_windows: Vec<Window>,
        decoded_windows: [Window; 4],
        size_windows: Vec<Window>,
    }

    impl Dict {
        fn new(f: FragmentHeader) -> Self {
            let decoded_value_max = f.decoded_value_max();
            let backref_value_max = f.backref_value_max();
            let lowbit_value_max = (backref_value_max + 1).min(4);
            let midbit_value_max = ((backref_value_max >> 2) + 1).min(256);
            let highbit_value_max = (backref_value_max >> 10) + 1;

            let lowbit_window = Window::new(lowbit_value_max.saturating_sub(1), lowbit_value_max);
            let highbit_window = Window::new(highbit_value_max.saturating_sub(1), f.highbit_count() + 1);
            let midbit_windows = (0..highbit_value_max)
                .map(|_| Window::new(midbit_value_max.saturating_sub(1), midbit_value_max))
                .collect();
            let decoded_windows = std::array::from_fn(|_| {
                Window::new(decoded_value_max.saturating_sub(1), f.decoded_count())
            });
            let mut size_windows = Vec::with_capacity(65);
            for i in 0..4 {
                for _ in 0..16 {
                    size_windows.push(Window::new(64, f.size_count[3 - i] as usize));
                }
            }
            size_windows.push(Window::new(64, f.size_count[0] as usize));

            Self {
                decoded_size: 0,
                backref_size: 0,
                decoded_value_max,
                backref_value_max,
                lowbit_value_max,
                lowbit_window,
                highbit_window,
                midbit_windows,
                decoded_windows,
                size_windows,
            }
        }

        fn step(&mut self, ctx: &mut Context, dst: &mut [u8], cursor: usize) -> Result<usize> {
            const REF_LIST: [usize; 4] = [0x80, 0xC0, 0x100, 0x200];

            let (idx1, mut v1) = self.size_windows[self.backref_size].decode(ctx);
            if let Some(i) = idx1 {
                v1 = ctx.decode_commit(65);
                self.size_windows[self.backref_size].values[i] = v1;
            }
            self.backref_size = v1 as usize;

            if self.backref_size == 0 {
                let w = &mut self.decoded_windows[cursor & 3];
                let (idx2, mut v2) = w.decode(ctx);
                if let Some(i) = idx2 {
                    v2 = ctx.decode_commit(self.decoded_value_max as u16);
                    w.values[i] = v2;
                }
                dst[cursor] = v2 as u8;
                self.decoded_size += 1;
                return Ok(1);
            }

            let backref_len = if self.backref_size < 61 {
                self.backref_size + 1
            } else {
                REF_LIST[self.backref_size - 61]
            };
            let backref_range = self.backref_value_max.min(self.decoded_size);

            let (idx3, mut v3) = self.lowbit_window.decode(ctx);
            if let Some(i) = idx3 {
                v3 = ctx.decode_commit(self.lowbit_value_max as u16);
                self.lowbit_window.values[i] = v3;
            }
            let (idx4, mut v4) = self.highbit_window.decode(ctx);
            if let Some(i) = idx4 {
                v4 = ctx.decode_commit((backref_range / 1024 + 1) as u16);
                self.highbit_window.values[i] = v4;
            }
            let mw = &mut self.midbit_windows[v4 as usize];
            let (idx5, mut v5) = mw.decode(ctx);
            if let Some(i) = idx5 {
                v5 = ctx.decode_commit(((backref_range / 4 + 1).min(256)) as u16);
                mw.values[i] = v5;
            }

            let dist = ((v4 as usize) << 10) + ((v5 as usize) << 2) + (v3 as usize) + 1;
            if dist > cursor {
                bail!("Oodle1 backref out of bounds (dist={dist}, cursor={cursor})");
            }
            self.decoded_size += backref_len;
            let actual = backref_len.min(dst.len() - cursor);
            for k in 0..actual {
                dst[cursor + k] = dst[cursor - dist + k];
            }
            Ok(backref_len)
        }
    }

    pub fn decompress(src: &[u8], dst: &mut [u8], stop0: usize, stop1: usize) -> Result<()> {
        if src.len() < 36 {
            bail!("Oodle1 stream too short");
        }
        let frags = [
            FragmentHeader::read(&src[0..12]),
            FragmentHeader::read(&src[12..24]),
            FragmentHeader::read(&src[24..36]),
        ];
        let stops = [stop0.min(dst.len()), stop1.min(dst.len()), dst.len()];
        let mut ctx = Context::new(&src[36..]);
        let mut cursor = 0usize;
        for (i, &stop) in stops.iter().enumerate() {
            if cursor >= stop {
                continue;
            }
            let mut dict = Dict::new(frags[i]);
            while cursor < stop {
                cursor += dict.step(&mut ctx, dst, cursor)?;
            }
        }
        Ok(())
    }
}

// ============================================================================
// Exact Granny2 BitKnit2 (`comp=4`) Pure-Rust Decompressor (MIT)
// ============================================================================
mod bitknit2 {
    use anyhow::{Result, bail};

    struct FreqTable {
        freq_bits: usize,
        vocab_size: usize,
        lookup_shift: usize,
        sums: Vec<u16>,
        lookup: Vec<u16>,
    }

    impl FreqTable {
        fn new(freq_bits: usize, vocab_size: usize, lookup_bits: usize) -> Self {
            Self {
                freq_bits,
                vocab_size,
                lookup_shift: freq_bits - lookup_bits,
                sums: vec![0; vocab_size + 1],
                lookup: vec![0; 1 << lookup_bits],
            }
        }

        #[inline]
        fn find_symbol(&self, code: u16) -> u16 {
            let mut sym = self.lookup[(code as usize) >> self.lookup_shift] as usize;
            while code >= self.sums[sym + 1] {
                sym += 1;
            }
            sym as u16
        }

        fn finish_update(&mut self) {
            let mut code = 0usize;
            let mut sym = 0usize;
            let mut next = self.sums[1] as usize;
            let limit = 1usize << self.freq_bits;
            let step = 1usize << self.lookup_shift;
            while code < limit {
                if code < next {
                    self.lookup[code >> self.lookup_shift] = sym as u16;
                    code += step;
                } else {
                    sym += 1;
                    next = self.sums[sym + 1] as usize;
                }
            }
        }
    }

    struct AdaptiveModel {
        adapt_interval: usize,
        freq_incr: u16,
        last_freq_incr: u16,
        cdf: FreqTable,
        acc: Vec<u16>,
        counter: usize,
    }

    impl AdaptiveModel {
        fn new(
            adapt_interval: usize,
            vocab_size: usize,
            num_min_prob: usize,
            freq_bits: usize,
            lookup_bits: usize,
        ) -> Self {
            let num_equiprob = vocab_size - num_min_prob;
            let total_sum = 1usize << freq_bits;
            let freq_incr = ((total_sum - vocab_size) / adapt_interval) as u16;
            let last_freq_incr =
                (1 + total_sum - vocab_size - freq_incr as usize * adapt_interval) as u16;
            let mut cdf = FreqTable::new(freq_bits, vocab_size, lookup_bits);
            for i in 0..num_equiprob {
                cdf.sums[i] = (((total_sum - num_min_prob) * i) / num_equiprob) as u16;
            }
            for i in num_equiprob..=vocab_size {
                cdf.sums[i] = (total_sum - vocab_size + i) as u16;
            }
            cdf.finish_update();
            Self {
                adapt_interval,
                freq_incr,
                last_freq_incr,
                cdf,
                acc: vec![1; vocab_size],
                counter: 0,
            }
        }

        #[inline]
        fn observe(&mut self, sym: u16) {
            let s = sym as usize;
            self.acc[s] = self.acc[s].wrapping_add(self.freq_incr);
            self.counter += 1;
            if self.counter == self.adapt_interval {
                self.counter = 0;
                self.acc[s] = self.acc[s].wrapping_add(self.last_freq_incr);
                let mut sum = 0i32;
                for i in 1..=self.cdf.vocab_size {
                    sum += self.acc[i - 1] as i32;
                    let cur = self.cdf.sums[i] as i32;
                    self.cdf.sums[i] = (cur + ((sum - cur) >> 1)) as u16;
                    self.acc[i - 1] = 1;
                }
                self.cdf.finish_update();
            }
        }
    }

    struct WordStream<'a> {
        bytes: &'a [u8],
        word_idx: usize,
        word_len: usize,
    }

    impl<'a> WordStream<'a> {
        fn new(bytes: &'a [u8]) -> Self {
            Self {
                bytes,
                word_idx: 0,
                word_len: bytes.len() / 2,
            }
        }
        #[inline]
        fn pop(&mut self) -> Result<u16> {
            if self.word_idx >= self.word_len {
                bail!("BitKnit2 stream underflow");
            }
            let o = self.word_idx * 2;
            self.word_idx += 1;
            Ok(u16::from_le_bytes([self.bytes[o], self.bytes[o + 1]]))
        }
        #[inline]
        fn peek(&self) -> Result<u16> {
            if self.word_idx >= self.word_len {
                bail!("BitKnit2 stream underflow");
            }
            let o = self.word_idx * 2;
            Ok(u16::from_le_bytes([self.bytes[o], self.bytes[o + 1]]))
        }
    }

    #[inline]
    fn maybe_refill(bits: &mut u32, src: &mut WordStream) -> Result<()> {
        if *bits < 0x10000 {
            *bits = (*bits << 16) | (src.pop()? as u32);
        }
        Ok(())
    }

    #[inline]
    fn pop_bits_single(bits: &mut u32, src: &mut WordStream, nbits: u32) -> Result<u32> {
        let sym = *bits & ((1u32 << nbits) - 1);
        *bits >>= nbits;
        maybe_refill(bits, src)?;
        Ok(sym)
    }

    #[inline]
    fn pop_bits(src: &mut WordStream, nbits: u32, s1: &mut u32, s2: &mut u32) -> Result<u32> {
        let res = pop_bits_single(s1, src, nbits)?;
        std::mem::swap(s1, s2);
        Ok(res)
    }

    #[inline]
    fn pop_model(
        src: &mut WordStream,
        model: &mut AdaptiveModel,
        s1: &mut u32,
        s2: &mut u32,
    ) -> Result<u32> {
        let fb = model.cdf.freq_bits as u32;
        let code = (*s1 & ((1u32 << fb) - 1)) as u16;
        let sym = model.cdf.find_symbol(code);
        let freq = (model.cdf.sums[sym as usize + 1] - model.cdf.sums[sym as usize]) as u32;
        let below = model.cdf.sums[sym as usize] as u32;
        *s1 = (*s1 >> fb) * freq + (code as u32) - below;
        maybe_refill(s1, src)?;
        model.observe(sym);
        std::mem::swap(s1, s2);
        Ok(sym as u32)
    }

    struct LruCache {
        entries: [u32; 8],
        order: u32,
    }

    impl LruCache {
        fn new() -> Self {
            Self {
                entries: [1; 8],
                order: 0x7654_3210,
            }
        }
        fn insert(&mut self, value: u32) {
            let s7 = (self.order >> 28) as usize;
            let s6 = ((self.order >> 24) & 15) as usize;
            self.entries[s7] = self.entries[s6];
            self.entries[s6] = value;
        }
        fn hit(&mut self, index: usize) -> u32 {
            let slot = (self.order >> (index * 4)) & 15;
            let rotate_mask = ((16u64 << (index * 4)) - 1) as u32;
            let rotated = ((self.order << 4) | slot) & rotate_mask;
            self.order = (self.order & !rotate_mask) | rotated;
            self.entries[slot as usize]
        }
    }

    pub fn decompress(src_bytes: &[u8], dst: &mut [u8]) -> Result<()> {
        let mut src = WordStream::new(src_bytes);
        if src.pop()? != 0x75B1 {
            bail!("Invalid BitKnit2 magic");
        }
        let mut cmd_models: [AdaptiveModel; 4] =
            std::array::from_fn(|_| AdaptiveModel::new(1024, 300, 36, 15, 10));
        let mut cache_models: [AdaptiveModel; 4] =
            std::array::from_fn(|_| AdaptiveModel::new(1024, 40, 0, 15, 10));
        let mut copy_off_model = AdaptiveModel::new(1024, 21, 0, 15, 10);
        let mut cache = LruCache::new();
        let mut delta_offset: usize = 1;
        let mut offset: usize = 0;

        while offset < dst.len() {
            let boundary = dst.len().min((offset & !0xFFFF) + 0x10000);
            if src.peek()? == 0 {
                src.pop()?;
                let avail = src.bytes.len() - src.word_idx * 2;
                let copy_len = avail.min(boundary - offset);
                let byte_pos = src.word_idx * 2;
                dst[offset..offset + copy_len]
                    .copy_from_slice(&src.bytes[byte_pos..byte_pos + copy_len]);
                offset += copy_len;
                src.word_idx += (copy_len + 1) / 2;
                continue;
            }

            // Decode initial rANS state
            let init0 = src.pop()? as u32;
            let init1 = src.pop()? as u32;
            let mut merged = (init0 << 16) | init1;
            let split = pop_bits_single(&mut merged, &mut src, 4)?;
            let mut s1 = merged >> split;
            maybe_refill(&mut s1, &mut src)?;
            let mut s2 = (merged << 16) | (src.pop()? as u32);
            let mask = (1u32 << (16 + split)) - 1;
            s2 = (s2 & mask) | (1u32 << (16 + split));

            if offset == 0 && offset < boundary {
                dst[offset] = pop_bits(&mut src, 8, &mut s1, &mut s2)? as u8;
                offset += 1;
            }

            while offset < boundary {
                let mi = offset & 3;
                let cmd = pop_model(&mut src, &mut cmd_models[mi], &mut s1, &mut s2)?;
                if cmd < 256 {
                    let prev = dst[offset - delta_offset];
                    dst[offset] = (cmd as u8).wrapping_add(prev);
                    offset += 1;
                } else {
                    let copy_len = if cmd < 288 {
                        (cmd - 254) as usize
                    } else {
                        let nb = cmd - 287;
                        let bits = pop_bits(&mut src, nb, &mut s1, &mut s2)?;
                        ((1u32 << nb) + bits + 32) as usize
                    };

                    let cache_ref = pop_model(&mut src, &mut cache_models[mi], &mut s1, &mut s2)?;
                    let copy_off = if cache_ref < 8 {
                        cache.hit(cache_ref as usize)
                    } else {
                        let off_len = pop_model(&mut src, &mut copy_off_model, &mut s1, &mut s2)?;
                        let mut off_bits = pop_bits(&mut src, off_len % 16, &mut s1, &mut s2)?;
                        if off_len >= 16 {
                            off_bits = (off_bits << 16) | (src.pop()? as u32);
                        }
                        let co = (32u32 << off_len) + (off_bits << 5) - 32 + (cache_ref - 7);
                        cache.insert(co);
                        co
                    };

                    delta_offset = copy_off as usize;
                    if delta_offset == 0 || delta_offset > offset {
                        bail!("BitKnit2 invalid offset {delta_offset} at {offset}");
                    }
                    let actual = copy_len.min(dst.len() - offset);
                    for _ in 0..actual {
                        dst[offset] = dst[offset - delta_offset];
                        offset += 1;
                    }
                }
            }
        }
        Ok(())
    }
}
