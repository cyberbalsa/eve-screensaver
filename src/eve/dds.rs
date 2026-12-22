use anyhow::{Result, bail};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_RESOURCE_MISC_TEXTURECUBE, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_IMMUTABLE, ID3D11Device, ID3D11ShaderResourceView,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
    DXGI_FORMAT_BC1_UNORM, DXGI_FORMAT_BC1_UNORM_SRGB, DXGI_FORMAT_BC2_UNORM,
    DXGI_FORMAT_BC2_UNORM_SRGB, DXGI_FORMAT_BC3_UNORM, DXGI_FORMAT_BC3_UNORM_SRGB,
    DXGI_FORMAT_BC4_SNORM, DXGI_FORMAT_BC4_UNORM, DXGI_FORMAT_BC5_SNORM, DXGI_FORMAT_BC5_UNORM,
    DXGI_FORMAT_BC6H_SF16, DXGI_FORMAT_BC6H_UF16, DXGI_FORMAT_BC7_UNORM,
    DXGI_FORMAT_BC7_UNORM_SRGB, DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM,
    DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_FORMAT_R16G16B16A16_FLOAT,
    DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC,
};

fn read_u32(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(data[off..off + 4].try_into().unwrap())
}

fn block_or_pixel_bytes(fmt: DXGI_FORMAT) -> Option<(u32, bool)> {
    match fmt {
        DXGI_FORMAT_BC1_UNORM
        | DXGI_FORMAT_BC1_UNORM_SRGB
        | DXGI_FORMAT_BC4_UNORM
        | DXGI_FORMAT_BC4_SNORM => Some((8, true)),
        DXGI_FORMAT_BC2_UNORM
        | DXGI_FORMAT_BC2_UNORM_SRGB
        | DXGI_FORMAT_BC3_UNORM
        | DXGI_FORMAT_BC3_UNORM_SRGB
        | DXGI_FORMAT_BC5_UNORM
        | DXGI_FORMAT_BC5_SNORM
        | DXGI_FORMAT_BC6H_UF16
        | DXGI_FORMAT_BC6H_SF16
        | DXGI_FORMAT_BC7_UNORM
        | DXGI_FORMAT_BC7_UNORM_SRGB => Some((16, true)),
        DXGI_FORMAT_R8_UNORM => Some((1, false)),
        DXGI_FORMAT_R8G8_UNORM => Some((2, false)),
        DXGI_FORMAT_B8G8R8A8_UNORM
        | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
        | DXGI_FORMAT_R8G8B8A8_UNORM
        | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => Some((4, false)),
        DXGI_FORMAT_R16G16B16A16_FLOAT => Some((8, false)),
        DXGI_FORMAT_R32G32B32A32_FLOAT => Some((16, false)),
        _ => None,
    }
}

fn to_srgb(fmt: DXGI_FORMAT) -> DXGI_FORMAT {
    match fmt {
        DXGI_FORMAT_BC1_UNORM => DXGI_FORMAT_BC1_UNORM_SRGB,
        DXGI_FORMAT_BC2_UNORM => DXGI_FORMAT_BC2_UNORM_SRGB,
        DXGI_FORMAT_BC3_UNORM => DXGI_FORMAT_BC3_UNORM_SRGB,
        DXGI_FORMAT_BC7_UNORM => DXGI_FORMAT_BC7_UNORM_SRGB,
        DXGI_FORMAT_R8G8B8A8_UNORM => DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
        DXGI_FORMAT_B8G8R8A8_UNORM => DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
        other => other,
    }
}

/// Uploads a raw EVE `.dds` file (2D or CubeMap, BC1..BC7, BC6H, RGBA/BGRA/BGR24/R8) to D3D11.
/// Set `srgb = true` for sRGB color maps (like EVE's AlbedoMap & GlowMap in linear lighting).
pub fn upload_dds(
    device: &ID3D11Device,
    raw: &[u8],
    srgb: bool,
) -> Result<ID3D11ShaderResourceView> {
    if raw.len() < 128 || &raw[..4] != b"DDS " {
        bail!("Invalid DDS header");
    }
    let height = read_u32(raw, 12);
    let width = read_u32(raw, 16);
    let mip_count = read_u32(raw, 28).max(1);
    let pf_flags = read_u32(raw, 80);
    let fourcc = read_u32(raw, 84);
    let rgb_bits = read_u32(raw, 88);
    let r_mask = read_u32(raw, 92);
    let caps2 = read_u32(raw, 112);

    let dx10 = fourcc == 0x30315844; // "DX10"
    let mut is_cube = (caps2 & 0x200) != 0;
    let mut expanded_rgba: Option<Vec<u8>> = None;

    let mut format = if dx10 {
        if raw.len() < 148 {
            bail!("Truncated DX10 DDS header");
        }
        let dxgi_val = read_u32(raw, 128);
        let misc_flag = read_u32(raw, 136);
        if (misc_flag & 0x4) != 0 {
            is_cube = true;
        }
        DXGI_FORMAT(dxgi_val as i32)
    } else if (pf_flags & 0x4) != 0 {
        // DDPF_FOURCC
        match fourcc {
            0x31545844 => DXGI_FORMAT_BC1_UNORM,                // DXT1
            0x33545844 => DXGI_FORMAT_BC2_UNORM,                // DXT3
            0x35545844 => DXGI_FORMAT_BC3_UNORM,                // DXT5
            0x31495441 | 0x55344342 => DXGI_FORMAT_BC4_UNORM,   // ATI1 / BC4U
            0x32495441 | 0x55354342 => DXGI_FORMAT_BC5_UNORM,   // ATI2 / BC5U
            113 => DXGI_FORMAT_R16G16B16A16_FLOAT,
            116 => DXGI_FORMAT_R32G32B32A32_FLOAT,
            other => bail!("Unsupported DDS FourCC 0x{other:08X}"),
        }
    } else if rgb_bits == 32 {
        if r_mask == 0x0000_00FF {
            DXGI_FORMAT_R8G8B8A8_UNORM
        } else {
            DXGI_FORMAT_B8G8R8A8_UNORM
        }
    } else if rgb_bits == 24 {
        // Expand legacy 24-bit BGR to 32-bit BGRA across all faces and mips
        let src = &raw[128..];
        let count = src.len() / 3;
        let mut out = Vec::with_capacity(count * 4);
        for chunk in src.chunks_exact(3) {
            out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
        }
        expanded_rgba = Some(out);
        DXGI_FORMAT_B8G8R8A8_UNORM
    } else if rgb_bits == 16 && (pf_flags & 0x20000) == 0 {
        DXGI_FORMAT_R8G8_UNORM
    } else if rgb_bits == 8 {
        DXGI_FORMAT_R8_UNORM
    } else {
        bail!("Unsupported uncompressed DDS bit depth {rgb_bits}");
    };

    if srgb {
        format = to_srgb(format);
    }

    let (bpe, compressed) = block_or_pixel_bytes(format)
        .ok_or_else(|| anyhow::anyhow!("Unsupported DXGI format {:?}", format))?;

    if width == 0 || height == 0 || width > 16384 || height > 16384 || mip_count > 16 {
        bail!("Invalid DDS dimensions {width}x{height} mips={mip_count}");
    }

    let faces = if is_cube { 6u32 } else { 1u32 };
    let payload: &[u8] = if let Some(ref buf) = expanded_rgba {
        buf.as_slice()
    } else {
        let start = if dx10 { 148 } else { 128 };
        &raw[start..]
    };

    let mut subresources = Vec::with_capacity((faces * mip_count) as usize);
    let mut offset = 0usize;
    let mut actual_mips = mip_count;

    // Verify how many mip levels actually fit in payload (some EVE DDS files declare extra mips)
    for face in 0..faces {
        for mip in 0..actual_mips {
            let w = (width >> mip).max(1);
            let h = (height >> mip).max(1);
            let (pitch, size) = if compressed {
                let bw = (w + 3) / 4;
                let bh = (h + 3) / 4;
                let p = bw * bpe;
                (p, p * bh)
            } else {
                let p = w * bpe;
                (p, p * h)
            };
            if offset + (size as usize) > payload.len() {
                if face == 0 && mip > 0 {
                    actual_mips = mip;
                    break;
                }
                bail!(
                    "Truncated DDS mip (face={face}, mip={mip}, need {}, have {})",
                    offset + size as usize,
                    payload.len()
                );
            }
            subresources.push(D3D11_SUBRESOURCE_DATA {
                pSysMem: unsafe { payload.as_ptr().add(offset) as *const _ },
                SysMemPitch: pitch,
                SysMemSlicePitch: size,
            });
            offset += size as usize;
        }
    }

    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: actual_mips,
        ArraySize: faces,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: if is_cube {
            D3D11_RESOURCE_MISC_TEXTURECUBE.0 as u32
        } else {
            0
        },
    };

    unsafe {
        let mut tex: Option<ID3D11Texture2D> = None;
        device.CreateTexture2D(&desc, Some(subresources.as_ptr()), Some(&mut tex))?;
        let tex = tex.unwrap();
        let mut srv: Option<ID3D11ShaderResourceView> = None;
        device.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
        Ok(srv.unwrap())
    }
}

/// Uploads a PNG image (e.g. EVE billboard fallback) as an RGBA8 D3D11 texture.
pub fn upload_png(
    device: &ID3D11Device,
    raw: &[u8],
    srgb: bool,
) -> Result<ID3D11ShaderResourceView> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(raw));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;
    let src = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => src
            .chunks_exact(3)
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => src
            .chunks_exact(2)
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Grayscale => src.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => bail!("Unsupported PNG color type {:?}", info.color_type),
    };
    upload_rgba8(device, info.width, info.height, &rgba, srgb)
}

/// Uploads a solid 1x1 RGBA8 texture (useful as default fallback for unbound EVE shader slots).
pub fn upload_rgba8(
    device: &ID3D11Device,
    width: u32,
    height: u32,
    rgba: &[u8],
    srgb: bool,
) -> Result<ID3D11ShaderResourceView> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: if srgb {
            DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
        } else {
            DXGI_FORMAT_R8G8B8A8_UNORM
        },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let data = D3D11_SUBRESOURCE_DATA {
        pSysMem: rgba.as_ptr() as *const _,
        SysMemPitch: width * 4,
        SysMemSlicePitch: width * height * 4,
    };
    unsafe {
        let mut tex: Option<ID3D11Texture2D> = None;
        device.CreateTexture2D(&desc, Some(&data), Some(&mut tex))?;
        let tex = tex.unwrap();
        let mut srv: Option<ID3D11ShaderResourceView> = None;
        device.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
        Ok(srv.unwrap())
    }
}
