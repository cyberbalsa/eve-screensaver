// Auxiliary Direct3D 11 HLSL shaders for EVE Screensaver.
// Note: Ship & station PBR surfaces are rendered by EVE Online's REAL compiled `.sm_hi` DXBC shaders!
// This file handles: depth/shadow prepass, screen-space shadow+SSAO feeding EVE's `.sm_hi` shaders,
// sRGB->linear HDR hull compositing + local lights, EVE cubemap skybox & sun photosphere,
// EVE planets, starfield, beacons, boosters, exhaust trails, repair beams, holograms, TAA, bloom & ACES!

#pragma pack_matrix(row_major)

cbuffer CameraData : register(b0)
{
    float4x4 VP;
    float4x4 PreviousVP;
    float4x4 SunVP;
    float4x4 InvVP;
    float4 EyeTime;       // xyz = eye, w = seconds
    float4 Forward;       // xyz = cam forward, w = 0
    float4 Right;         // xyz = cam right / proj.m11, w = jitter.x
    float4 Up;            // xyz = cam up / proj.m22, w = jitter.y
    float4 Sun;           // xyz = sun dir, w = glare
    float4 Key;           // xyz = sun radiance, w = disc radius
    float4 Ambient;       // xyz = ambient, w = shadow texel world size
    float4 Bounce;        // xyz = bounce, w = 1 / shadowSize
    float4 Fill;          // xyz = fill axis, w = light count
    float4 Fog;           // xyz = mist color, w = density
    float4 Weather;       // x = hazeCeiling, y = hazeHeight, z = 0, w = skyYaw
    float4 Sky;           // xyz = skyTint, w = star strength
    float4 SkyLift;       // xyz = skyLift, w = 0
    float4 Planet;        // xyz = planet center, w = planet radius
    float4 Air;           // xyz = air scatter color, w = 0
    float4 Size;          // xy = 1/wh, zw = wh
    float4 Lens;          // x = exposure, y = bloom, z = 0, w = hasHistory
    float4 SolarUV;       // xy = sun uv, z = visible, w = angular radius in uv
    float4 Lights[24];    // 12 pairs of (pos.xyz, range) & (radiance.xyz, 0)
};

cbuffer ObjectData : register(b1)
{
    float4x4 World;
    float4x4 OldWorld;
    float4x4 NormalMatrix;
    float4 Diffuse;
    float4 Emission;
    float4 Properties;
};

cbuffer Effects : register(b2)
{
    float4 Step;
};

SamplerState Film : register(s0);
SamplerState Tile : register(s1);
SamplerState Surface : register(s2);
SamplerComparisonState Compare : register(s3);

static const float PI = 3.14159265;
float sq(float x) { return x * x; }
float peak(float3 c) { return max(c.r, max(c.g, c.b)); }
float luminance(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }

struct Screen
{
    float4 position : SV_POSITION;
    float2 uv : TEXCOORD0;
};

Screen Fullscreen(uint id : SV_VertexID)
{
    Screen o;
    o.uv = float2((id << 1) & 2, id & 2);
    o.position = float4(o.uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}

float2 projectUV(float4 p)
{
    return float2(0.5, -0.5) * p.xy / max(0.0001, p.w) + 0.5;
}

float3 viewRay(float2 uv)
{
    float2 xy = uv * float2(2, -2) + float2(-1, 1) - float2(Right.w, Up.w);
    return Forward.xyz + Right.xyz * xy.x + Up.xyz * xy.y;
}

float interleaved(float2 p)
{
    return frac(52.982 * frac(dot(p, float2(0.06711056, 0.00583715))));
}

// ============================================================================
// 1. Depth / Shadow Prepass (for EVE ships, stations & instanced attachments)
// ============================================================================
struct EveMeshIn
{
    float3 p : POSITION;
    uint4 blend : BLENDINDICES;
    float2 uv : TEXCOORD0;
    float4 tangent : TANGENT;
    float2 uv2 : TEXCOORD1;
    float3 n : NORMAL;
};

struct MountIn
{
    float4 r0 : TEXCOORD8;
    float4 r1 : TEXCOORD9;
    float4 r2 : TEXCOORD10;
    float4 pr0 : TEXCOORD11;
    float4 pr1 : TEXCOORD12;
    float4 pr2 : TEXCOORD13;
    int id : TEXCOORD14;
};

float3 applyMount(float3 p, MountIn m)
{
    float4 q = float4(p, 1.0);
    return float3(dot(q, m.r0), dot(q, m.r1), dot(q, m.r2));
}

float4 ShadowVs(EveMeshIn v) : SV_POSITION
{
    return mul(mul(float4(v.p, 1.0), World), SunVP);
}

float4 ShadowInstancedVs(EveMeshIn v, MountIn m) : SV_POSITION
{
    float3 lp = applyMount(v.p, m);
    return mul(mul(float4(lp, 1.0), World), SunVP);
}

float4 DepthPrepassVs(EveMeshIn v) : SV_POSITION
{
    return mul(mul(float4(v.p, 1.0), World), VP);
}

float4 DepthPrepassInstancedVs(EveMeshIn v, MountIn m) : SV_POSITION
{
    float3 lp = applyMount(v.p, m);
    return mul(mul(float4(lp, 1.0), World), VP);
}

// ============================================================================
// 2. Screen-Space PCF Shadow + HBAO/SSAO Mask -> Feeds EVE's REAL .sm_hi shaders!
//    Outputs: SV_Target0 = SSAOMap (t1), SV_Target1 = EveSpaceSceneShadowMap (t2)
// ============================================================================
Texture2D<float> MainDepth : register(t0);
Texture2D<float> SunDepth : register(t1);

struct SsaoShadowOut
{
    float ssao : SV_Target0;
    float shadow : SV_Target1;
};

float3 worldFromDepth(float2 uv, float d)
{
    float4 clip = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    float4 w = mul(clip, InvVP);
    return w.xyz / w.w;
}

SsaoShadowOut ShadowSsaoPs(Screen i)
{
    SsaoShadowOut o;
    o.ssao = 1.0;
    o.shadow = 1.0;

    float2 uv = i.uv;
    float d = MainDepth.SampleLevel(Film, uv, 0);
    if (d <= 0.000001) return o;

    float3 pos = worldFromDepth(uv, d);
    float dR = MainDepth.SampleLevel(Film, uv + float2(Size.x, 0), 0);
    float dU = MainDepth.SampleLevel(Film, uv + float2(0, Size.y), 0);
    float3 pR = worldFromDepth(uv + float2(Size.x, 0), dR > 0 ? dR : d);
    float3 pU = worldFromDepth(uv + float2(0, Size.y), dU > 0 ? dU : d);
    float3 n = normalize(cross(pU - pos, pR - pos));
    if (dot(n, EyeTime.xyz - pos) < 0) n = -n;

    // 3x3 PCF Sun Shadow Map
    float4 coord = mul(float4(pos + n * Ambient.w * 0.72, 1.0), SunVP);
    float2 suv = projectUV(coord);
    float edge = max(abs(suv.x - 0.5), abs(suv.y - 0.5));
    if (edge < 0.5 && coord.z >= 0.0 && coord.z <= 1.0)
    {
        float bias = Bounce.w * (0.3 + 0.9 * (1.0 - saturate(dot(n, Sun.xyz))));
        float depthCmp = coord.z - bias;
        float sum = 0.0;
        [unroll] for (int x = -1; x <= 1; ++x)
        [unroll] for (int y = -1; y <= 1; ++y)
            sum += SunDepth.SampleCmpLevelZero(Compare, suv + float2(x, y) * Bounce.w, depthCmp);
        o.shadow = lerp(sum / 9.0, 1.0, smoothstep(0.42, 0.5, edge));
    }

    // Multi-tap Screen-Space Contact AO
    float noise = interleaved(i.position.xy);
    float2 dir = float2(cos(noise * 6.28318), sin(noise * 6.28318));
    float2 axis = dir * Size.xy;
    float ao = 0.0;
    [unroll] for (int k = 0; k < 6; ++k)
    {
        float2 off = (2.4 + k * 2.6) * axis;
        float a = MainDepth.SampleLevel(Film, uv + off, 0);
        float b = MainDepth.SampleLevel(Film, uv - off, 0);
        float2 rel = (float2(a, b) - d) / max(d, 1e-6);
        float2 shade = clamp(rel * (34.0 / (1.0 + 0.27 * k)), -1.0, 1.0) * saturate(1.0 - abs(rel) * 5.0);
        ao += saturate((shade.x + shade.y) * 0.72 - 0.08);
        axis = mul(float2x2(-0.73737, -0.6755, 0.6755, -0.73737), axis);
    }
    o.ssao = saturate(1.0 - ao * 0.085);
    return o;
}

// ============================================================================
// 3. EVE Skybox + Sun Photosphere + Linearize EVE Hull HDR + Local Point Lights
// ============================================================================
Texture2D<float4> HullSrgbHdr : register(t0);
Texture2D<float2> HullVelocity : register(t1);
Texture2D<float> SceneDepth : register(t2);
TextureCube<float4> DeepSky : register(t3);
Texture2D<float4> StarDust : register(t4);
Texture2D<float4> Granules : register(t5);
Texture2D<float4> SunSpots : register(t6);
Texture2D<float4> Radiation : register(t7);
Texture2D<float4> Plasma : register(t8);

struct SceneOut
{
    float4 colour : SV_Target0;
    float2 velocity : SV_Target1;
};

float3 celestial(float3 direction)
{
    float azimuth = Weather.w * 2.0 * PI;
    float s = sin(azimuth), c = cos(azimuth);
    float3 d = float3(c * direction.x - s * direction.z, direction.y, -s * direction.x - c * direction.z);
    return max(0.0, DeepSky.SampleLevel(Film, d, 0).xyz);
}

float2 sphereUV(float3 d)
{
    return float2(atan2(d.x, -d.z) / (2.0 * PI) + 0.5 + Weather.w, 0.5 - asin(clamp(d.y, -1.0, 1.0)) / PI);
}

float3 atmosphere(float3 ray, float3 colour)
{
    float3 delta = Planet.xyz - EyeTime.xyz;
    float3 v = delta - ray * dot(delta, ray);
    float r = max(Planet.w, 0.001);
    float height = length(v) / r - 1.0;
    float light = saturate(0.46 - 0.64 * dot(Sun.xyz, v / r));
    float3 a = Air.rgb * (0.1 + 1.7 * light) + Key.rgb * 0.03 * pow(light, 6.0);
    float density = exp2(-max(0.0, height) * 170.0);
    float corona = exp2(-max(0.0, height) * 38.0);
    return colour * (1.0 - 0.64 * density) + a * (1.25 * density + 0.1 * corona);
}

float3 photosphere(float3 dir, float3 sky)
{
    float alignment = dot(dir, Sun.xyz);
    if (alignment < 0.15 || Sun.w <= 0.0) return sky;
    float3 right = normalize(cross(Sun.xyz, float3(0, 1, 0)));
    float3 up = cross(right, Sun.xyz);
    float2 local = float2(dot(dir, right), dot(dir, up)) / max(0.0001, Key.w);
    float r = length(local);
    float radiusPixels = max(1.0, SolarUV.w * Size.w);
    float width = 1.06 / radiusPixels;
    float disc = 1.0 - smoothstep(1.0 - width * 0.61, 1.0 + width * 0.6, r);
    float time = EyeTime.w;
    float3 spectrum = Radiation.SampleLevel(Film, float2(0.77, 0.5), 0).rgb;
    float3 gas = Plasma.SampleLevel(Film, float2(0.58, 0.5), 0).rgb;
    float3 glow = lerp(gas * gas, Key.rgb / max(0.01, peak(Key.rgb)), 0.42);
    float skirt = exp(-abs(r - 1.0) * 7.4);
    float halo = 0.22 * skirt + 0.38 / (1.0 + 2.3 * r * r) + 0.003 / (0.021 + dot(dir - Sun.xyz, dir - Sun.xyz));
    float3 energy = halo * glow * smoothstep(0.15, 0.54, alignment);
    if (r < 1.64)
    {
        float a = atan2(local.y, local.x) / (2.0 * PI);
        float2 flow = float2(a * 3.0 + 0.00057 * time, 0.38 + 0.29 * (1.0 - r) + time * 0.004);
        float spot = SunSpots.SampleLevel(Tile, flow, 1.7).r;
        float2 flares = float2(a * 5.0 + spot * 0.009, 0.38 + 0.086 * (1.0 - r) + time * 0.005);
        float4 spikes = Granules.SampleLevel(Tile, flares, 0.72);
        float height = 0.011 + 0.16 * abs(spikes.a - 0.38) + 0.012 * spot;
        float flaring = exp(-abs(r - 1.0) / height) * (0.043 + 0.9 * pow(spot, 2.0) + max(0.0, spikes.x - 0.47) * 3.0);
        float rim = exp2(-abs(r - 1.0) * 45.0);
        energy += gas * (flaring * 1.3 + rim * 1.7) + Plasma.SampleLevel(Film, float2(0.96, 0.5), 0).rgb * rim * rim * 0.91;
    }
    if (disc > 0.0)
    {
        float z = sqrt(saturate(1.0 - dot(local, local)));
        float2 coord = float2(atan2(local.x, z) / (2.0 * PI), -asin(clamp(local.y, -1.0, 1.0)) / PI);
        coord += float2(0.42 + time * 0.00123, 0.5);
        float mip = max(0.0, log2(370.0 / radiusPixels) - 0.28);
        float4 ripple = Granules.SampleLevel(Tile, coord, mip);
        float2 pushed = coord + 0.042 * (ripple.rg - 0.5) + float2(time * 0.00045, 0.0);
        float4 activity = SunSpots.SampleLevel(Tile, pushed * 1.23, mip);
        float4 fine = Granules.SampleLevel(Tile, pushed * float2(2.6, 2.0) + float2(0.01, -time * 0.0012), mip);
        float4 flake = SunSpots.SampleLevel(Tile, coord * 2.9 + float2(0.02, time * 0.0003), mip + 0.36);
        float temperature = saturate(0.42 + 2.4 * (ripple.a - 0.38) + 0.85 * (fine.a - 0.38) + 0.27 * activity.r + 0.12 * flake.r);
        float3 ramp = Radiation.SampleLevel(Film, float2(temperature, 0.5), 0).rgb;
        float3 live = ramp * ramp * (1.52 + 2.9 * temperature) + 0.17 * spectrum;
        live *= 0.65 + 0.95 * activity.a + 0.25 * flake.r;
        live += float3(0.91, 0.96, 1.0) * 0.47 * pow(temperature, 9.0);
        live += spectrum * max(0.0, 1.3 * pow(1.0 - z, 4.0));
        live *= lerp(1.0, 0.53, smoothstep(0.034, 0.185, Key.w));
        live += glow * (0.7 + 5.4 * exp(-Key.w * 32.0)) * (1.0 - smoothstep(0.029, 0.093, Key.w));
        energy += live * disc;
    }
    return sky * (1.0 - disc) + Sun.w * energy;
}

float3 extendedSrgbToLinear(float3 s)
{
    float3 lo = max(0.0, s) / 12.92;
    float3 hi = pow(max(0.0, (s + 0.055) / 1.055), 2.4);
    return (s <= 0.04045) ? lo : hi;
}

SceneOut CompositeAndSkyPs(Screen i)
{
    SceneOut o;
    int3 xy = int3(int2(i.position.xy), 0);
    float d = SceneDepth.Load(xy);
    float4 hullRaw = HullSrgbHdr.Load(xy);

    if (d > 0.000001 && hullRaw.a > 0.5)
    {
        // Exact lossless inverse of EVE `.sm_hi`'s extended sRGB output -> true linear HDR!
        float3 rgb = extendedSrgbToLinear(hullRaw.rgb);

        // Local point lights (Jita undock, Keepstar flight deck, ORE repair sparks)
        // modulated by hull surface brightness so accents wrap naturally onto dark metal hulls!
        int nLights = (int)Fill.w;
        if (nLights > 0)
        {
            float3 pos = worldFromDepth(i.uv, d);
            float dR = SceneDepth.SampleLevel(Film, i.uv + float2(Size.x, 0), 0);
            float dU = SceneDepth.SampleLevel(Film, i.uv + float2(0, Size.y), 0);
            float3 pR = worldFromDepth(i.uv + float2(Size.x, 0), dR > 0 ? dR : d);
            float3 pU = worldFromDepth(i.uv + float2(0, Size.y), dU > 0 ? dU : d);
            float3 n = normalize(cross(pU - pos, pR - pos));
            float3 v = normalize(EyeTime.xyz - pos);
            if (dot(n, v) < 0) n = -n;
            float3 surfRefl = 0.030 + 0.11 * min(rgb, 1.0);

            [loop] for (int k = 0; k < nLights; ++k)
            {
                float4 light = Lights[2 * k];
                float3 axis = light.xyz - pos;
                float dist2 = dot(axis, axis);
                float atten = dist2 / max(0.001, sq(light.w));
                if (atten < 1.0)
                {
                    float3 l = axis * rsqrt(max(1e-6, dist2));
                    float nl = saturate(dot(n, l));
                    float3 h = normalize(v + l);
                    float spec = pow(saturate(dot(n, h)), 36.0) * 0.14;
                    float3 lit = Lights[2 * k + 1].rgb * sq(1.0 - atten) / (0.35 + atten * 5.0);
                    rgb += lit * (surfRefl * nl + spec * nl);
                }
            }
        }

        // Subtle volumetric distance mist matching EVE scene atmosphere
        if (Fog.w > 0.00001)
        {
            float3 pos = worldFromDepth(i.uv, d);
            float dist = length(EyeTime.xyz - pos);
            float3 v = (EyeTime.xyz - pos) / max(0.001, dist);
            float forward = pow(saturate(dot(-v, Sun.xyz)), 8.0);
            float3 farLight = Fog.rgb + Key.rgb * (0.015 * forward) * Sun.w;
            float trans = exp(-min(18.0, Fog.w * dist));
            rgb = lerp(farLight, rgb, trans);
        }

        o.colour = float4(min(rgb, 60.0), 0.0);
        // EVE's `.sm_hi` outputs velocity as (prevUV - curUV); invert to match Resolve's (curUV - prevUV)
        o.velocity = -HullVelocity.Load(xy);
        return o;
    }

    // Clear sky: EVE BC6H Nebula Cubemap + EVE Stardust + EVE Sun Photosphere + Planet Atmosphere Limb
    float3 dir = normalize(viewRay(i.uv));
    float2 coord = sphereUV(dir);
    float3 stars = StarDust.SampleLevel(Tile, coord * float2(6.0, 3.0), 0).rgb;
    stars *= 0.76 * stars + 0.16;
    stars = stars * (0.72 + 1.8 * peak(stars)) * Sky.w;
    float3 rgb = celestial(dir) * Sky.rgb + stars * 1.64 + SkyLift.rgb;
    rgb = photosphere(dir, rgb);
    if (Planet.w > 0.0) rgb = atmosphere(dir, rgb);
    o.colour = float4(rgb, 1.0);
    o.velocity = i.uv - projectUV(mul(float4(dir, 0.0), PreviousVP));
    return o;
}

// ============================================================================
// 4. EVE Neighbouring Star Catalogue (`universe_emitter.gr2`)
// ============================================================================
Texture2D<float4> Tex0 : register(t0);
Texture2D<float4> Tex1 : register(t1);
Texture2D<float4> Tex2 : register(t2);
Texture2D<float4> Tex3 : register(t3);
Texture2D<float4> Tex4 : register(t4);
Texture2D<float4> Tex5 : register(t5);
TextureCube<float4> EnvCube : register(t6);

struct StarPoint
{
    float4 position : SV_POSITION;
    float2 uv : TEXCOORD0;
    float3 energy : TEXCOORD1;
};

StarPoint StarVs(uint vertex : SV_VertexID, uint id : SV_InstanceID, float3 p : POSITION)
{
    StarPoint o;
    float azimuth = Weather.w * 2.0 * PI;
    float c = cos(azimuth), s = sin(azimuth);
    float3 v = p - float3(8.2e6, -4.2e6, -3.8e6);
    float nearStar = saturate(6.5e6 / max(1.0, length(v)));
    float3 ray = normalize(float3(c * v.x - s * v.z, v.y, -s * v.x - c * v.z));
    float4 clip = mul(float4(ray, 0.0), VP);
    float2 corners[6] = { float2(0, 0), float2(1, 0), float2(0, 1), float2(1, 0), float2(1, 1), float2(0, 1) };
    float2 uv = corners[vertex];
    float size = max(3.7, (0.0038 + 0.0081 * nearStar) * Size.w);
    clip.xy += (2.0 * uv - 1.0) * size * 2.0 * Size.xy * clip.w;
    clip.z = 0.0;
    o.position = clip;
    o.uv = 0.5 * (uv + float2(id % 2, (id / 2) % 2));
    o.energy = float3(frac(id * 0.61803), (0.008 + sq(nearStar) * 0.83) * Sky.w, size);
    return o;
}

float4 StarPs(StarPoint i) : SV_TARGET
{
    float map = Tex0.SampleLevel(Film, i.uv, max(0.0, log2(87.0 / i.energy.z))).r;
    float3 rgb = Tex1.SampleLevel(Film, float2(i.energy.x, 0.5), 0).rgb;
    return float4(map * i.energy.y * rgb * 2.13, 0.0);
}

// ============================================================================
// 5. EVE Planets (`planetsphere.gr2` + EVE planetary height/cloud/lava/moon maps)
// ============================================================================
struct PlanetVert
{
    float4 clip : SV_POSITION;
    float3 world : TEXCOORD0;
    float2 uv : TEXCOORD1;
    float3 local : TEXCOORD2;
    float4 previous : TEXCOORD3;
    float2 uv2 : TEXCOORD4;
};

PlanetVert PlanetVs(EveMeshIn v)
{
    PlanetVert o;
    float4 w = mul(float4(v.p, 1.0), World);
    o.clip = mul(w, VP);
    o.world = w.xyz;
    o.uv = v.uv;
    o.local = v.p;
    o.previous = mul(mul(float4(v.p, 1.0), OldWorld), PreviousVP);
    o.uv2 = v.uv2;
    return o;
}

SceneOut PlanetPs(PlanetVert i)
{
    float3 v = normalize(EyeTime.xyz - i.world);
    float3 n = normalize(i.world - World[3].xyz);
    float mu = dot(v, n);
    clip(mu);
    float3 sun = Sun.xyz;
    float nl = dot(n, sun);
    float3 land = Tex0.Sample(Surface, i.uv).rgb;
    float3 direct = pow(saturate(nl + 0.025), 0.67) * (0.64 + 0.11 * Key.rgb);
    float3 indirect = Ambient.rgb * 0.045;
    float limb = 1.0 - mu;
    float3 spec = 0.0, night = 0.0;

    float2 uv = i.uv;
    float3 pole = normalize(World[1].xyz);
    float3 east = normalize(cross(pole, n));
    float3 north = cross(n, east);
    float h = land.r;
    float2 du = float2(1.0 / 4096.0, 0.0);
    float gx = Tex0.Sample(Surface, uv + du.xy).r - Tex0.Sample(Surface, uv - du.xy).r;
    float gy = Tex0.Sample(Surface, uv + du.yx).r - Tex0.Sample(Surface, uv - du.yx).r;
    float3 gradient = east * gx + north * gy;
    float tilt = (Properties.z == 7) ? 2.93 : 3.8;
    float3 bump = normalize(n + tilt * gradient);
    float steep = saturate(0.5 - 2.3 * length(gradient));
    float facing = dot(bump, sun);

    if (Properties.z == 3) // Terra
    {
        float elev = smoothstep(0.166, 0.174, h);
        float coast = exp(-abs(h - 0.17) * 110.0);
        float3 ocean = lerp(float3(0.002, 0.014, 0.047), float3(0.016, 0.159, 0.21), coast);
        float3 soil = lerp(float3(0.039, 0.084, 0.046), float3(0.31, 0.19, 0.093), saturate(0.87 - 1.85 * steep + coast));
        float ice = smoothstep(0.336, 0.51, h + 0.27 * pow(abs(dot(n, pole)), 5.0));
        float3 rock = lerp(soil, float3(0.89, 0.92, 0.95), ice);
        float relief = clamp(1.0 + 1.26 * (facing - nl), 0.18, 1.6);
        land = lerp(ocean, rock * relief, elev);
        float2 wind = uv + float2(EyeTime.w * 0.000061, 0.0);
        float cloud = Tex3.Sample(Surface, wind).r;
        float shade = Tex3.Sample(Surface, wind + float2(0.001, 0.0008)).r;
        cloud = saturate(pow(cloud, 1.74) * 1.39);
        land = lerp(land * (1.0 - shade * 0.6), float3(0.76, 0.82, 0.89), cloud);
        float highlight = saturate(dot(n, normalize(v + sun)));
        spec = (0.31 * pow(highlight, 175.0) + 0.024 * pow(highlight, 37.0)) * (1.0 - elev) * Key.rgb * (1.0 - cloud) * smoothstep(0.0, 0.11, nl);
        float town = Tex2.Sample(Surface, uv * float2(8.0, 4.0)).r;
        float road = Tex2.Sample(Surface, uv * float2(3.0, 2.0) + 0.23).r;
        float settlement = (town + 0.51 * road) * elev * (0.17 + 1.3 * coast) * saturate(1.0 - h);
        night = float3(3.2, 1.44, 0.55) * settlement * (1.0 - cloud * 0.9) * (1.0 - smoothstep(-0.18, 0.12, nl));
        indirect += float3(0.024, 0.05, 0.105);
    }
    else if (Properties.z == 4) // Gas Giant
    {
        float2 wind = uv + float2(EyeTime.w * 0.000077, 0.0);
        float4 belts = Tex0.Sample(Surface, wind);
        float turbulence = Tex3.Sample(Surface, wind * float2(11.0, 6.0)).r;
        float4 storm = Tex1.Sample(Surface, wind * float2(4.0, 2.0));
        float band = dot(belts.rgb, float3(0.33, 0.56, 0.11)) + (storm.a - 0.63) * 0.08 + (turbulence - 0.23) * 0.05;
        land = lerp(float3(0.58, 0.49, 0.34), float3(0.95, 0.91, 0.78), smoothstep(0.16, 0.84, band));
        land *= 0.90 + 0.22 * belts.r;
        direct = pow(saturate(nl + 0.08), 0.58) * (0.72 + 0.10 * Key.rgb);
        indirect += float3(0.085, 0.088, 0.095);
    }
    else if (Properties.z == 5) // Lava / Cinder
    {
        float4 veins = Tex3.Sample(Surface, uv * float2(6.0, 3.0));
        float heat = saturate(0.5 + (0.112 - h) * 7.0 + veins.r * 0.8 - veins.a * 1.7);
        land = float3(0.074, 0.052, 0.045) * (0.35 + 2.6 * h) * saturate(0.58 + 1.6 * (facing - nl));
        night = float3(1.0, 0.135, 0.014) * sq(heat) * (0.22 + 7.0 * veins.r);
        night += float3(2.0, 1.0, 0.23) * sq(sq(heat)) * max(0.0, veins.r - 0.18) * 6.0;
        indirect += 0.052;
    }
    else if (Properties.z == 6) // Ice / Tundra
    {
        float2 frost = Tex3.Sample(Surface, uv * float2(10.0, 5.0)).rg;
        land = lerp(float3(0.019, 0.081, 0.162), float3(0.71, 0.87, 0.96), smoothstep(0.18, 0.72, h + frost.g * 0.28));
        land *= clamp(0.7 + facing - nl + frost.r, 0.1, 1.5);
        spec = pow(saturate(dot(bump, normalize(v + sun))), 58.0) * 0.085 * Key.rgb;
        indirect += 0.037;
    }
    else if (Properties.z == 7) // EVE SimpleMoon.sm_hi + p_moon_jita4-4_moonbase.black
    {
        // Exact constants extracted from `res:/dx9/model/worldobject/planet/template/moon/p_moon_jita4-4_moonbase.black`
        const float2 fresnelFactors = float2(4.5121, 1.9);
        const float roughness = 0.6989;
        const float randomSeed = 12.0;
        const float3 detailsFactors = float3(1.9424, 1.3135, 1.0705);
        const float detailsTiling = 3.0;
        const float rampBias = 0.1757;
        const float3 ramp1 = float3(0.3843, 0.3725, 0.3608);
        const float3 ramp2 = float3(0.6471, 0.6431, 0.6275);
        const float3 ramp3 = float3(0.1804, 0.1922, 0.1922);
        const float3 detailMaskColor = float3(0.8157, 0.7804, 0.7490);
        const float3 moonFresnelColor = float3(0.6902, 0.6863, 0.6863);

        // Dual heightmap sampling (`NormalHeight1` = Tex0, `NormalHeight2` = Tex4) in both equirectangular & polar UVs
        float4 seed = randomSeed * float4(0.1, 0.01, 0.01, 0.1);
        float4 poleUV = float4(i.uv2 * 0.75, i.uv2 * 0.50) + seed;
        float4 equiUV = float4(uv * float2(3.0, 1.5), uv * float2(2.0, 1.0)) + seed;

        float poleGrad = Tex5.Sample(Surface, uv).r;
        float invPole = 1.0 - poleGrad;
        float poleMask = saturate(2.0 * invPole * invPole * invPole);

        float hPole = min(Tex4.Sample(Surface, poleUV.xy).r, Tex0.Sample(Surface, poleUV.zw).r);
        float hEqui = min(Tex4.Sample(Surface, equiUV.xy).r, Tex0.Sample(Surface, equiUV.zw).r);
        float mh = lerp(hEqui, hPole, poleMask);

        // Exact 4-tap product gradient normal from SimpleMoon.sm_hi (scaled by 200.0 & Roughness)
        float eU1 = Tex4.Sample(Surface, equiUV.xy + float2(0.000366, 0.0)).r * Tex0.Sample(Surface, equiUV.zw + float2(0.000244, 0.0)).r;
        float eU0 = Tex4.Sample(Surface, equiUV.xy - float2(0.000366, 0.0)).r * Tex0.Sample(Surface, equiUV.zw - float2(0.000244, 0.0)).r;
        float eV1 = Tex4.Sample(Surface, equiUV.xy + float2(0.0, 0.000366)).r * Tex0.Sample(Surface, equiUV.zw + float2(0.0, 0.000244)).r;
        float eV0 = Tex4.Sample(Surface, equiUV.xy - float2(0.0, 0.000366)).r * Tex0.Sample(Surface, equiUV.zw - float2(0.0, 0.000244)).r;
        float2 eqSlope = normalize(float3((eU0 - eU1) * 200.0, (eV0 - eV1) * 200.0, 2.0)).xy * roughness;
        float3 eqN = normalize(float3(eqSlope * mh, sqrt(max(0.0, 1.0 - dot(eqSlope, eqSlope)))));

        float pU1 = Tex4.Sample(Surface, poleUV.xy + float2(0.000366, 0.0)).r * Tex0.Sample(Surface, poleUV.zw + float2(0.000244, 0.0)).r;
        float pU0 = Tex4.Sample(Surface, poleUV.xy - float2(0.000366, 0.0)).r * Tex0.Sample(Surface, poleUV.zw - float2(0.000244, 0.0)).r;
        float pV1 = Tex4.Sample(Surface, poleUV.xy + float2(0.0, 0.000366)).r * Tex0.Sample(Surface, poleUV.zw + float2(0.0, 0.000244)).r;
        float pV0 = Tex4.Sample(Surface, poleUV.xy - float2(0.0, 0.000366)).r * Tex0.Sample(Surface, poleUV.zw - float2(0.0, 0.000244)).r;
        float2 poSlope = normalize(float3((pU0 - pU1) * 200.0, (pV0 - pV1) * 200.0, 2.0)).xy * roughness;
        float3 poN = normalize(float3(poSlope * mh, sqrt(max(0.0, 1.0 - dot(poSlope, poSlope)))));

        float3 tsN = normalize(lerp(eqN, poN, poleMask));
        float3 moonN = normalize(east * tsN.x + north * tsN.y + n * tsN.z);

        // Exact SimpleMoon DetailTexture (`moondetail02_p.dds`) & 3-stop height color ramp
        float3 detPole = Tex3.Sample(Surface, i.uv2 * (detailsTiling * 0.25)).rgb;
        float3 detEqui = Tex3.Sample(Surface, uv * float2(detailsTiling * 2.0, detailsTiling)).rgb;
        float3 det = lerp(detEqui, detPole, poleMask);

        float detMod = lerp(det.r * detailsFactors.x, det.b * detailsFactors.z, mh);
        float rampT = mh / rampBias;
        float3 rampCol = lerp(lerp(ramp3, ramp2, saturate(rampT)), ramp1, saturate(rampT - 1.0));
        float3 moonAlbedo = lerp(rampCol * detMod, detailMaskColor, saturate(det.g * detailsFactors.y));

        // Exact SimpleMoon Fresnel + ReflectionMap cubemap (mip 4, 1.5x saturation)
        float mnl = dot(moonN, sun);
        float halfL = saturate((mnl + 1.0) * 0.5);
        float shiftL = (mnl + 1.0) * 0.5 - 0.1;
        float wrap = pow(max(0.0001, halfL * 0.91), 1.063);
        float rimW = (0.9 - 2.0 * abs(0.5 - wrap)) * pow(saturate(1.0 - dot(v, sun)), 3.0);
        float fres = pow(max(0.0001, 1.0 - saturate(dot(n, v))), fresnelFactors.x);
        float3 fresCol = fres * fresnelFactors.y * moonFresnelColor;
        float3 reflMask = max(0.0, saturate(poleGrad * pow(max(0.0001, fresCol), 0.6) * max(0.0, rimW)) - 0.3);

        float3 halfVec = normalize(lerp(n, sun, 0.5));
        float3 reflDir = reflect(-sun, halfVec);
        float3 envSample = EnvCube.SampleLevel(Film, reflDir, 4.0).rgb;
        float envLuma = dot(envSample, float3(0.299, 0.587, 0.114));
        envSample = (envSample - envLuma) * 1.5 + envLuma;
        moonAlbedo = lerp(moonAlbedo, envSample, reflMask);

        // SimpleMoon lighting in sRGB space -> exact sRGB-to-linear conversion matching EVE
        float sunTerm = max(shiftL * shiftL * shiftL, wrap * halfL) * 0.9 + halfL * 0.1;
        float3 sunNorm = Key.rgb / max(peak(Key.rgb), 0.01);
        float3 sunKey = lerp(float3(1.0, 1.0, 1.0), sunNorm, 0.55) * 2.35;
        float3 envFill = (0.48 + 0.52 * envSample) * lerp(float3(0.78, 0.86, 0.96), Ambient.rgb / max(peak(Ambient.rgb), 0.01), 0.35);
        float3 srgbLit = moonAlbedo * (sunKey * sunTerm * (1.0 + fresCol * 0.65) + envFill * (0.48 + 0.52 * wrap))
                       + moonAlbedo * (1.0 - halfL) * (1.0 - wrap) * envFill * 0.55;
        // Subtle cool silver limb glow matching Jita IV-4 in-game SimpleMoon Fresnel rim
        srgbLit += fresCol * (0.20 + 0.34 * halfL) * (0.55 + 0.45 * envSample);

        float3 linearMoon = extendedSrgbToLinear(max(0.0, srgbLit));

        // Jita IV - Moon 4 MoonBase (`p_moon_jita4-4_moonbase.black`: subtle footprint + golden city web)
        float2 baseUV = i.local.xy * float2(1.52, -1.52) + 0.5;
        float4 baseMap = Tex1.Sample(Film, baseUV);
        float4 lightsMap = Tex2.Sample(Film, baseUV);
        float onBase = step(0.72, i.local.z) * step(max(abs(baseUV.x - 0.5), abs(baseUV.y - 0.5)), 0.5);
        linearMoon = lerp(linearMoon, linearMoon * (0.76 + 0.36 * baseMap.rgb), onBase * baseMap.a * 0.60);
        float cityMask = dot(lightsMap.rgb, float3(0.78, 0.58, 0.30));
        night = float3(3.6, 2.75, 1.45) * cityMask * onBase;

        float3 rgbMoon = (linearMoon + night) * Diffuse.rgb * Emission.w;
        SceneOut mo;
        mo.colour = float4(rgbMoon, 0.0);
        mo.velocity = i.clip.xy * Size.xy - projectUV(i.previous);
        return mo;
    }

    float3 rgb = (land * (direct + indirect) + spec + night) * Diffuse.rgb * Emission.w;
    if (Properties.w > 0.5)
    {
        float light = saturate(0.46 + 0.64 * nl);
        float3 airColour = Air.rgb * (0.1 + 1.7 * light) + Key.rgb * 0.03 * pow(light, 6.0);
        rgb = rgb * (1.0 - 0.35 * pow(limb, 4.0)) + airColour * (0.7 * pow(limb, 5.0) + 0.8 * pow(limb, 18.0) + 0.055 * light);
        if (Properties.z != 4.0) // Earthlike sunset scatter only on terrestrial worlds, not gas giants
        {
            float sunset = exp(-abs(nl) * 16.0) * smoothstep(0.05, 0.83, limb);
            rgb += float3(1.0, 0.27, 0.055) * sunset * (0.11 + 0.48 * pow(limb, 5.0));
        }
    }

    SceneOut o;
    o.colour = float4(rgb, 0.0);
    o.velocity = i.clip.xy * Size.xy - projectUV(i.previous);
    return o;
}

// ============================================================================
// 6. Beacons, Boosters, Exhaust Trails, ORE Repair Beams & Station Holograms
// ============================================================================
struct BeaconIn
{
    float4 a : MOUNT0;
    float4 b : MOUNT1;
    float4 c : MOUNT2;
};

struct Signal
{
    float4 p : SV_POSITION;
    float2 uv : TEXCOORD0;
    float3 flux : TEXCOORD1;
};

Signal BeaconVs(uint vertexId : SV_VertexID, BeaconIn item)
{
    Signal result;
    float2 corners[6] = { float2(0, 0), float2(1, 0), float2(0, 1), float2(1, 0), float2(1, 1), float2(0, 1) };
    result.uv = corners[vertexId];
    float3 position = mul(float4(item.a.xyz, 1.0), World).xyz;
    float range = max(0.001, length(position - EyeTime.xyz));
    float radius = length(World[0].xyz) * item.a.w;
    bool jet = item.c.w < 0.0;
    float3 axis = jet ? normalize(mul(float4(item.c.xyz, 0.0), World).xyz) : 0.0;
    float facing = jet ? saturate(dot(axis, (EyeTime.xyz - position) / range)) : 1.0;
    position += axis * radius * 0.23;
    float4 clip = mul(float4(position, 1.0), VP);
    float r = radius * Size.w / max(0.001, clip.w * length(Up.xyz) * 2.0);
    float size = jet ? clamp(r * 3.0, 1.85, 105.0) : clamp(r * 2.15, 1.45, 7.2);
    float2 delta = (result.uv * 2.0 - 1.0) * size;
    clip.xy += delta * 2.0 * Size.xy * clip.w;
    clip.z *= jet ? 1.006 : 1.001;
    result.p = clip;
    float cycle = frac(EyeTime.w * item.c.w + item.b.w);
    float fade = item.c.w > 0.0 ? 0.11 + 0.89 * smoothstep(0.76, 0.98, cos(cycle * 6.28318)) : 1.0;
    float strength = jet ? (0.009 + pow(facing, 1.5)) * 1.62 : (0.18 + 0.82 * saturate(r * 2.5)) * 3.8;
    if (!jet) strength *= Properties.x > 0.0 ? (0.42 + 0.35 * saturate(r * 2.2)) : 0.78;
    else strength *= (0.53 + 1.65 * Emission.z) * saturate(r * 14.7);
    result.flux = item.b.rgb * strength * fade * Emission.w;
    return result;
}

float4 LampPs(Signal i) : SV_TARGET
{
    float4 map = Tex0.Sample(Film, i.uv);
    float energy = max(map.r, map.a * 0.6) * max(map.r, map.a);
    return float4(i.flux * energy, 0.0);
}

struct Plume
{
    float4 clip : SV_POSITION;
    float3 shape : TEXCOORD0;
    float3 colour : TEXCOORD1;
};

Plume TrailVs(EveMeshIn v, BeaconIn item)
{
    Plume o;
    float3 engine = mul(float4(item.a.xyz, 1.0), World).xyz;
    float3 axis = normalize(mul(float4(item.c.xyz, 0.0), World).xyz);
    float3 observer = normalize(EyeTime.xyz - engine);
    float3 right = normalize(cross(observer, axis) + float3(0, 0.000001, 0));
    float3 up = cross(axis, right);
    float throttle = Emission.w;
    float size = length(World[0].xyz);
    float t = (v.p.z + v.uv.x) / 100.0;
    float width = size * clamp(item.a.w * 1.83, 0.017, 0.133);
    float span = size * (0.088 + 2.12 * throttle * throttle);
    float3 position = engine + axis * (span * t);
    position += Emission.xyz * (size * t * t * throttle * throttle * 0.24);
    float3 local = (right * v.p.x + up * v.p.y * 0.041) * width * (1.0 + 1.3 * t);
    o.clip = mul(float4(position + local, 1.0), VP);
    o.shape = float3(v.p.xy, t);
    o.colour = max(float3(0.07, 0.25, 0.47), item.b.rgb) * (0.18 + 1.9 * throttle) * (0.17 + 0.83 * length(cross(axis, observer)));
    return o;
}

float4 ExhaustPs(Plume i) : SV_TARGET
{
    float2 uv = float2(abs(i.shape.x) + 0.5, 0.764 * (1.0 - i.shape.z));
    float signal = Tex0.SampleLevel(Film, uv, 0).r;
    float core = exp(-abs(i.shape.x) * 7.0 - i.shape.z * 4.0);
    float weight = 1.0 - smoothstep(0.31, 0.5, abs(i.shape.x));
    return float4(i.colour * (signal * 0.86 + core * 0.51) * weight * sq(1.0 - i.shape.z), 0.0);
}

struct BeamOut
{
    float4 clip : SV_POSITION;
    float3 shape : TEXCOORD0;
    float3 colour : TEXCOORD1;
    float2 meta : TEXCOORD2; // x = pulse_speed, y = style
};

BeamOut BeamVs(EveMeshIn v)
{
    BeamOut o;
    float t = saturate((v.p.z + v.uv.x) * 0.01);
    float3 origin = Diffuse.xyz;
    float3 contact = Emission.xyz;
    float3 position = lerp(origin, contact, t);
    float3 along = normalize(contact - origin + float3(0, 0, 0.00001));
    float3 sight = normalize(EyeTime.xyz - position);
    float3 across = normalize(cross(sight, along) + float3(0, 0.00001, 0));

    float baseWidth = max(0.01, World[0].w);
    float pulseSpeed = Properties.x;
    int style = (int)round(Properties.y);

    float profile = 1.0 + 0.33 * sin(PI * t) + 1.34 * pow(abs(2.0 * t - 1.0), 12.0);
    if (style == 1) // Laser: razor-tight beam with subtle end flare
    {
        profile = 0.85 + 0.65 * pow(abs(2.0 * t - 1.0), 10.0);
    }
    else if (style == 2) // Triglavian disintegrator: braided harmonic pinch
    {
        float braid = 0.22 * sin(t * 28.0 - EyeTime.w * 11.0 + Diffuse.w * 6.28318);
        profile = 1.0 + 0.28 * sin(PI * t) + braid;
        position += across * (baseWidth * 0.32 * sin(t * 18.0 - EyeTime.w * 9.0 + Diffuse.w * 6.28318)) * sin(PI * t);
    }
    else if (style == 3) // Titan Doomsday: colossal plasma column
    {
        profile = 1.0 + 0.45 * sin(PI * t) + 0.9 * pow(1.0 - t, 8.0);
    }
    else if (style == 4) // Mining beam: gentle widening toward asteroid contact
    {
        profile = 0.72 + 0.78 * t + 0.25 * sin(PI * t);
    }
    else if (style == 5) // Warp / Cynosural pillar: soft tapered ends
    {
        profile = 0.45 + 0.85 * sin(PI * t);
    }

    float3 local = across * v.p.x * (baseWidth * profile);
    o.clip = mul(float4(position + local, 1.0), VP);
    o.clip.z *= 1.0006;
    o.shape = float3(v.p.x, frac(EyeTime.w * pulseSpeed + Diffuse.w), t);
    o.colour = World[0].rgb * Emission.w;
    o.meta = float2(pulseSpeed, Properties.y);
    return o;
}

float4 BeamPs(BeamOut i) : SV_TARGET
{
    int style = (int)round(i.meta.y);
    float4 beam = Tex0.SampleLevel(Film, float2(i.shape.x + 0.5, 0.5), 0);
    float phase = frac(i.shape.y * 2.0 - i.shape.z * 0.87);
    float4 pulse = Tex1.SampleLevel(Film, float2(0.5, phase), 0);
    float ends = pow(abs(2.0 * i.shape.z - 1.0), 16.0);

    if (style == 0) // Legacy ORE repair beam (pixel-identical)
    {
        float flicker = 0.58 + 1.34 * pulse.a * smoothstep(0.24, 0.8, phase) * (1.0 - smoothstep(0.83, 1.0, phase));
        float3 core = float3(0.34, 0.93, 1.26) * (beam.x * 2.6 + beam.a * 0.26);
        float3 stream = pulse.grb * beam.r * 2.62 * (1.0 - smoothstep(0.84, 1.0, phase));
        float3 energy = (core + stream) * flicker + ends * float3(2.6, 2.0, 0.9) * beam.a;
        return float4(energy * i.colour, 0.0);
    }
    else if (style == 1) // Laser (Amarr tachyon / pulse / CONCORD precision)
    {
        float coreMask = pow(saturate(beam.x), 2.2);
        float shimmer = 0.82 + 0.26 * sin(i.shape.z * 22.0 - i.shape.y * 12.566);
        float3 energy = lerp(i.colour, float3(1.0, 0.98, 0.94) * max(1.2, peak(i.colour)), coreMask * 0.72);
        float body = (beam.x * 2.8 + beam.a * 0.45) * shimmer + ends * 2.2 * beam.a;
        return float4(energy * body, 0.0);
    }
    else if (style == 2) // Triglavian entropic disintegrator
    {
        float p2 = frac(i.shape.y * 3.1 + i.shape.z * 1.45);
        float4 pulse2 = Tex1.SampleLevel(Film, float2(0.5, p2), 0);
        float wave = 0.70 + 0.48 * sin(i.shape.z * 26.0 - i.shape.y * 18.85);
        float hot = pow(saturate(beam.x), 1.8);
        float3 col = lerp(i.colour, float3(1.0, 0.78, 0.42) * max(1.4, peak(i.colour)), hot * 0.65);
        float body = (beam.x * 2.7 + beam.a * 0.55) * wave * (0.75 + 0.75 * max(pulse.a, pulse2.a)) + ends * 2.8 * beam.a;
        return float4(col * body, 0.0);
    }
    else if (style == 3) // Titan Doomsday lance
    {
        float ring = smoothstep(0.30, 0.72, pulse.a) * (1.0 - smoothstep(0.75, 0.98, phase));
        float coreMask = pow(saturate(beam.x), 1.35);
        float3 whiteHot = float3(1.0, 0.98, 0.95) * max(1.8, peak(i.colour));
        float3 col = lerp(i.colour, whiteHot, coreMask * 0.78);
        float body = (coreMask * 3.8 + beam.a * 0.95) * (0.85 + 0.65 * ring) + ends * 3.2 * beam.a;
        return float4(col * body, 0.0);
    }
    else if (style == 4) // Mining / tractor beam
    {
        float motes = 0.55 + 0.95 * pulse.a;
        float body = (beam.x * 1.65 + beam.a * 0.42) * motes + ends * 1.4 * beam.a;
        return float4(i.colour * body, 0.0);
    }
    else // Warp / Cynosural vertical pillar
    {
        float taper = smoothstep(0.0, 0.14, i.shape.z) * smoothstep(1.0, 0.86, i.shape.z);
        float drift = 0.75 + 0.45 * pulse.a;
        float coreMask = pow(saturate(beam.x), 2.0);
        float3 col = lerp(i.colour, float3(0.95, 0.98, 1.0) * max(1.2, peak(i.colour)), coreMask * 0.62);
        return float4(col * (beam.x * 2.4 + beam.a * 0.65) * taper * drift, 0.0);
    }
}

struct FxQuadOut
{
    float4 clip : SV_POSITION;
    float2 uv : TEXCOORD0;
    float4 colour : TEXCOORD1; // rgb = HDR color, w = style
    float2 aux : TEXCOORD2;    // x = phase / length, y = unused
};

FxQuadOut TracerVs(uint id : SV_VertexID, BeaconIn item)
{
    float2 corners[6] = { float2(0, -1), float2(1, -1), float2(0, 1), float2(1, -1), float2(1, 1), float2(0, 1) };
    float2 c = corners[id];
    float3 head = item.a.xyz;
    float3 tail = item.b.xyz;
    float3 pos = lerp(head, tail, c.x);
    float3 axis = normalize(head - tail + float3(0, 0, 0.00001));
    float3 viewDir = normalize(EyeTime.xyz - pos);
    float3 side = cross(viewDir, axis);
    float sideLen = length(side);
    side = (sideLen > 0.001) ? (side / sideLen) : normalize(Up.xyz);

    float4 centerClip = mul(float4(pos, 1.0), VP);
    float worldHalfW = item.a.w;
    float minWorldW = 1.45 * centerClip.w * Size.y / max(0.001, length(Up.xyz));
    float halfW = max(worldHalfW, minWorldW * 0.5);

    FxQuadOut o;
    o.clip = mul(float4(pos + side * (c.y * halfW), 1.0), VP);
    o.clip.z *= 1.0008;
    o.uv = float2(c.x, c.y * 0.5 + 0.5);
    o.colour = float4(item.c.rgb * item.c.w, item.b.w);
    o.aux = float2(length(head - tail), 0.0);
    return o;
}

float4 TracerPs(FxQuadOut i) : SV_TARGET
{
    int style = (int)round(i.colour.w);
    float t = i.uv.x; // 0 = head, 1 = tail
    float across = abs(i.uv.y * 2.0 - 1.0);
    float edge = 1.0 - smoothstep(0.15, 1.0, across);
    float core = exp(-across * across * 9.0);

    if (style == 1) // Plasma bolt (Gallente blaster)
    {
        float pill = exp(-sq((t - 0.28) * 2.2)) * exp(-across * across * 4.5);
        float tailFade = sq(1.0 - t) * edge;
        float3 col = lerp(i.colour.rgb, float3(1.0, 1.0, 1.0) * max(1.3, peak(i.colour.rgb)), pill * 0.72);
        return float4(col * (pill * 2.8 + tailFade * 1.1), 0.0);
    }
    else if (style == 2) // Missile plume (`exhaust` tex)
    {
        float exhaustMask = Tex0.SampleLevel(Film, float2(across * 0.5 + 0.5, saturate(t * 0.85)), 0).r;
        float headFlare = exp(-t * 14.0) * exp(-across * across * 6.0);
        float smoke = exhaustMask * sq(1.0 - t) * edge;
        float3 tip = float3(1.0, 0.94, 0.80) * max(1.4, peak(i.colour.rgb));
        return float4(i.colour.rgb * (smoke * 1.9 + core * (1.0 - t) * 0.85) + tip * headFlare * 3.4, 0.0);
    }
    else // Ballistic tracer (railgun / artillery / autocannon)
    {
        float headHot = exp(-t * 5.0) * core;
        float streak = pow(saturate(1.0 - t), 1.6) * (core * 2.1 + edge * 0.55);
        float3 col = lerp(i.colour.rgb, float3(1.0, 0.98, 0.94) * max(1.3, peak(i.colour.rgb)), headHot * 0.75);
        return float4(col * (streak + headHot * 1.8), 0.0);
    }
}

FxQuadOut BurstVs(uint id : SV_VertexID, BeaconIn item)
{
    float2 corners[6] = { float2(0, 0), float2(1, 0), float2(0, 1), float2(1, 0), float2(1, 1), float2(0, 1) };
    float2 uv = corners[id];
    float2 xy = uv * 2.0 - 1.0;
    float radius = item.a.w;
    int style = (int)round(item.c.y);
    float xStretch = (style == 2) ? 1.85 : 1.0; // CynoFlare gets subtle anamorphic width

    float3 rAxis = normalize(Right.xyz);
    float3 uAxis = normalize(Up.xyz);
    float3 pos = item.a.xyz + rAxis * (xy.x * radius * xStretch) + uAxis * (xy.y * radius);

    FxQuadOut o;
    o.clip = mul(float4(pos, 1.0), VP);
    o.clip.z *= 1.0015;
    o.uv = uv;
    o.colour = float4(item.b.rgb * item.b.w, item.c.y);
    o.aux = float2(item.c.x, xStretch);
    return o;
}

float4 BurstPs(FxQuadOut i) : SV_TARGET
{
    int style = (int)round(i.colour.w);
    float phase = i.aux.x;
    float2 centered = i.uv * 2.0 - 1.0;
    float2 circ = float2(centered.x * i.aux.y, centered.y);
    float d = length(centered);
    float edgeFade = 1.0 - smoothstep(0.68, 1.0, d);
    if (edgeFade <= 0.0001) return 0;

    float2 rotUV;
    float ang = phase * 1.7 + EyeTime.w * 0.35;
    float ca = cos(ang), sa = sin(ang);
    rotUV = float2(centered.x * ca - centered.y * sa, centered.x * sa + centered.y * ca) * 0.5 + 0.5;

    float spark = Tex0.SampleLevel(Film, i.uv, 0).r;     // lamp
    float glow = Tex1.SampleLevel(Film, i.uv, 0).r;      // lens
    float rays = Tex2.SampleLevel(Film, rotUV, 0).r;     // starburst
    float hStreak = Tex3.SampleLevel(Film, float2(i.uv.x, saturate((i.uv.y - 0.5) * 2.4 + 0.5)), 0).r; // streak

    float tightGlow = pow(saturate(glow), 2.4);
    float pinpoint = pow(saturate(spark), 2.6);
    float3 base = i.colour.rgb;
    float3 hot = float3(1.0, 0.98, 0.95) * max(1.0, peak(base));

    if (style == 0) // ShieldHit: crisp expanding shock ring + subtle core
    {
        float ringR = 0.28 + 0.48 * frac(phase);
        float ring = exp(-sq((d - ringR) * 18.0)) * (1.0 - frac(phase) * 0.65);
        float3 col = base * (ring * 1.45 + tightGlow * 0.55) + hot * (pinpoint * 0.75 + ring * 0.20);
        return float4(col * edgeFade, 0.0);
    }
    else if (style == 1) // Explosion: colorful fiery core + sharp rays + controlled halo
    {
        float3 col = base * (tightGlow * 1.15 + rays * 0.85) + hot * (pinpoint * 1.35 + pow(saturate(glow), 5.0) * 0.85);
        return float4(col * edgeFade, 0.0);
    }
    else if (style == 2) // CynoFlare: translucent glowing lighthouse + spinning rays + cyan streak
    {
        float pulse = 0.84 + 0.20 * sin(EyeTime.w * 4.5 + phase * 6.28318);
        float circFade = 1.0 - smoothstep(0.62, 1.0, length(circ));
        float3 col = base * (tightGlow * 0.95 * circFade + rays * 0.78 * circFade + hStreak * 0.90)
                   + hot * (pinpoint * 1.10 * circFade);
        return float4(col * pulse * edgeFade, 0.0);
    }
    else // MuzzleFlash: crisp compact turret flash
    {
        float3 col = base * (tightGlow * 0.65 + rays * 0.95) + hot * pinpoint * 1.15;
        return float4(col * edgeFade, 0.0);
    }
}

struct BoardIn
{
    float4 center : MOUNT0;
    float4 right : MOUNT1;
    float4 up : MOUNT2;
    float4 colour : MOUNT3;
};

struct DisplayOut
{
    float4 clip : SV_POSITION;
    float4 uv : TEXCOORD0;
    float4 flux : TEXCOORD1;
};

DisplayOut PanelVs(uint id : SV_VertexID, BoardIn source)
{
    float2 corners[6] = { float2(0, 0), float2(1, 0), float2(0, 1), float2(1, 0), float2(1, 1), float2(0, 1) };
    DisplayOut o;
    float2 uv = corners[id];
    float3 p = source.center.xyz + source.right.xyz * (uv.x - 0.5) + source.up.xyz * (0.5 - uv.y);
    o.clip = mul(mul(float4(p, 1.0), World), VP);
    o.clip.z *= 1.00045;
    float dim = Properties.x;
    float2 cell = float2(fmod(source.center.w, dim), floor(source.center.w / dim));
    o.uv = float4(uv, (cell + 0.01 + 0.98 * uv) / dim);
    o.flux = source.colour;
    return o;
}

float4 HologramPs(DisplayOut i) : SV_TARGET
{
    float2 st = i.uv.xy;
    float phase = EyeTime.w;
    float3 source = i.flux.rgb;
    float4 texel = Tex1.Sample(Film, i.uv.zw);
    float3 colour = source * texel.rgb;
    float3 noise = Tex0.Sample(Tile, st * float2(1.8, 2.6) + phase * float2(0.014, 0.035)).rgb;
    if (Properties.y == 1)
    {
        float second = Tex0.Sample(Tile, st * float2(2.0, 1.1) - phase * float2(0.024, 0.018)).r;
        colour *= (0.05 + 0.28 * noise.x * second) * float3(0.55, 1.5, 2.5);
    }
    else if (Properties.y == 2)
    {
        colour *= max(texel.a, peak(texel.rgb)) * (0.44 + noise.r * 0.33);
    }
    else if (Properties.y == 3)
    {
        // Real EVE Online Jita 4-4 Caldari corporate billboard wall (`miniatlas_caldari_01a.dds`)
        float3 frame = Tex2.Sample(Film, st).rgb;
        float scan = 0.92 + 0.08 * cos(110.0 * st.y - phase * 1.43);
        float3 tint = lerp(float3(1.0, 1.0, 1.0), saturate(source), 0.18);
        return float4(tint * frame * scan * (0.48 + noise.r * 0.10), 0.0);
    }
    else if (Properties.y == 4)
    {
        colour = source * Tex0.Sample(Film, st).rgb * 1.45;
    }
    else if (Properties.y == 5)
    {
        // Volumetric spotlight cone beam (`spotlightSets`)
        float4 cone = Tex0.Sample(Film, st);
        float edge = smoothstep(0.0, 0.28, st.x) * smoothstep(1.0, 0.72, st.x);
        float along = (1.0 - st.y) * smoothstep(0.0, 0.14, st.y);
        float beam = max(cone.r, cone.a) * edge * along;
        return float4(source * beam * 0.13, 0.0);
    }
    else
    {
        colour *= 0.65 + 0.35 * noise.r;
    }
    return float4(colour * min(1.10, 0.34 * Properties.w), 0.0);
}

struct ChildFxOut
{
    float4 clip : SV_POSITION;
    float2 uv : TEXCOORD0;
    float2 uv1 : TEXCOORD1;
    float3 worldNormal : TEXCOORD2;
};

ChildFxOut ChildFxVs(EveMeshIn v)
{
    ChildFxOut o;
    o.clip = mul(mul(float4(v.p, 1.0), World), VP);
    o.clip.z *= 1.0005;
    o.uv = v.uv;
    o.uv1 = v.uv2;
    o.worldNormal = normalize(mul(float4(v.n, 0.0), World).xyz);
    return o;
}

float4 ChildFxPs(ChildFxOut i) : SV_TARGET
{
    int mode = (int)round(Properties.z);
    if (mode >= 2)
    {
        // Projected EVE Hull Decal (`EveSpaceObjectDecal`): clip cleanly to [-1, 1]^3 decal box!
        clip(1.0 - abs(i.uv1.x));
        if (i.uv.x < 0.0 || i.uv.x > 1.0 || i.uv.y < 0.0 || i.uv.y > 1.0)
            discard;
    }
    float2 sampleUv = i.uv * Emission.xy + Emission.zw;
    float4 tex = Tex0.Sample(Surface, sampleUv);
    float4 maskTex = (Properties.x > 0.5) ? Tex1.Sample(Surface, sampleUv) : float4(1.0, 1.0, 1.0, 1.0);
    float mask = max(maskTex.r, maskTex.a * 0.85);
    if (mode == 2)
    {
        // Projected Glow Decal (`decalglowv5`: glowing window arrays, landing strips, neon strips)
        float alpha = (Properties.x > 0.5) ? maskTex.r : max(tex.a, peak(tex.rgb));
        clip(alpha - 0.02);
        return float4(tex.rgb * Diffuse.rgb * alpha * Properties.w, 0.0);
    }
    if (mode == 3)
    {
        // Projected Shaded Hull Marking / Faction Logo (`decalv5`: DCM, Navy, Citadel ID, Logos)
        float alpha = (Properties.x > 0.5) ? maskTex.r : tex.a;
        clip(alpha - 0.03);
        float nl = saturate(dot(normalize(i.worldNormal), Sun.xyz));
        float3 lit = tex.rgb * Diffuse.rgb * (Key.rgb * (0.28 * nl) + Ambient.rgb * 0.24 + float3(0.05, 0.055, 0.065));
        return float4(lit, saturate(alpha * 0.92));
    }
    float3 rgb = tex.rgb * Diffuse.rgb * mask;
    if (Properties.y > 0.5)
    {
        // Additive FX (3D Jita 4-4 crest, pulse windows, holo projectors, hangar veil)
        return float4(rgb * max(tex.a, 0.45) * Properties.w, 0.0);
    }
    // Alpha-blended corporate billboards (crisp, un-blown-out, legible ads!)
    float a = saturate(tex.a * mask * Diffuse.a);
    return float4(rgb * 0.92, a);
}

// ============================================================================
// 7. Optics Post-Processing: Sun Shafts, Catmull-Rom TAA, HDR Bloom, ACES Grade
// ============================================================================
Texture2D<float4> PostSrc : register(t0);
Texture2D<float4> PostHistory : register(t1);
Texture2D<float2> PostSpeed : register(t2);
Texture2D<float4> PostLensLight : register(t4);
Texture2D<float4> PostBloom : register(t5);
Texture2D<float4> CoronaStreaks : register(t6);
Texture2D<float4> FrontElement : register(t7);
Texture2D<float4> BlueStreak : register(t8);
Texture2D<float4> SoftBloom : register(t9);

float4 LightShaftsPs(Screen input) : SV_TARGET
{
    float2 uv = input.uv;
    float noise = interleaved(input.position.xy);
    float2 toSun = SolarUV.xy - uv;
    float r = length(toSun * float2(Size.z / Size.w, 1.0));
    float rays = 0.0;
    float disk = 0.0;
    if (SolarUV.z > 0.0 && r < 1.1 && Sun.w > 0.0)
    {
        [unroll] for (int s = 0; s < 24; ++s)
        {
            float f = (s + noise) / 24.0;
            float2 coords = uv + toSun * (0.88 * f);
            float window = PostSrc.SampleLevel(Film, coords, 0).a;
            rays += window * (1.0 - f);
        }
        rays *= 0.083333 * pow(saturate(1.0 - r / 1.1), 3.0);
        [unroll] for (int x = -1; x <= 1; ++x)
        [unroll] for (int y = -1; y <= 1; ++y)
            disk += PostSrc.SampleLevel(Film, SolarUV.xy + float2(x, y) * SolarUV.w * 0.55, 0).a / 9.0;
    }
    return float4(rays, 1.0, disk, 1.0);
}

float3 previousPixel(float2 uv)
{
    float2 p = uv * Size.zw - 0.5;
    float2 cell = floor(p);
    float2 f = p - cell, f2 = f * f;
    float2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    float2 w1 = 1.0 + f2 * (-2.5 + 1.5 * f);
    float2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    float2 w3 = f2 * (-0.5 + 0.5 * f);
    float2 w = w1 + w2;
    float2 a = (cell - 0.5) * Size.xy;
    float2 b = (cell + 0.5 + w2 / w) * Size.xy;
    float2 c = (cell + 2.5) * Size.xy;
    float3 rgb = PostHistory.SampleLevel(Film, b, 0).rgb * (w.x * w.y);
    rgb += PostHistory.SampleLevel(Film, float2(a.x, b.y), 0).rgb * (w0.x * w.y);
    rgb += PostHistory.SampleLevel(Film, float2(c.x, b.y), 0).rgb * (w3.x * w.y);
    rgb += PostHistory.SampleLevel(Film, float2(b.x, a.y), 0).rgb * (w.x * w0.y);
    rgb += PostHistory.SampleLevel(Film, float2(b.x, c.y), 0).rgb * (w.x * w3.y);
    return rgb / (1.0 - (w0.x + w3.x) * (w0.y + w3.y));
}

float4 TaaResolvePs(Screen i) : SV_TARGET
{
    int2 xy = int2(i.position.xy);
    float3 centre = PostSrc.Load(int3(xy, 0)).rgb;
    float3 mn = centre, mx = centre;
    float2 jitter = float2(Right.w, -Up.w) * 0.5;
    float3 total = 0.0;
    float sum = 0.0;
    [unroll] for (int y = -1; y <= 1; ++y)
    [unroll] for (int x = -1; x <= 1; ++x)
    {
        float3 s = PostSrc.Load(int3(clamp(xy + int2(x, y), 0, int2(Size.zw) - 1), 0)).rgb;
        mn = min(mn, s);
        mx = max(mx, s);
        float2 d = float2(x, y) - jitter * Size.zw;
        float weight = exp2(-3.6 * dot(d, d)) / (1.0 + 0.07 * luminance(s));
        total += s * weight;
        sum += weight;
    }
    float3 light = PostLensLight.SampleLevel(Film, i.uv, 0).rgb;
    float3 shafts = light.x * Key.rgb * Sun.w * 0.005;
    centre = total / sum + shafts;
    float2 oldUV = i.uv - PostSpeed.Load(int3(xy, 0)) + jitter;
    if (Lens.w == 0.0 || any(oldUV < 0.0) || any(oldUV > 1.0))
        return float4(max(0.0, centre), 1.0);
    float3 old = previousPixel(oldUV);
    float3 lo = mn + shafts, hi = mx + shafts;
    float3 pad = 0.001 + 0.025 * centre;
    old = clamp(old, lo - pad, hi + pad);
    float weight = 0.087 + 0.162 * saturate(length((oldUV - i.uv) * Size.zw) * 0.11);
    return float4(max(0.0, lerp(old, centre, weight)), 1.0);
}

float3 tap(float2 uv) { return PostSrc.SampleLevel(Film, uv, 0).rgb; }

float4 BloomShrinkPs(Screen i) : SV_TARGET
{
    float2 d = Step.xy;
    float2 uv = i.uv;
    float3 rgb = 0.25 * tap(uv);
    rgb += 0.125 * (tap(uv + float2(d.x, d.y)) + tap(uv + float2(-d.x, d.y))
        + tap(uv + float2(d.x, -d.y)) + tap(uv - d));
    rgb += 0.0625 * (tap(uv + float2(0, 2.0 * d.y)) + tap(uv - float2(0, 2.0 * d.y))
        + tap(uv + float2(2.0 * d.x, 0)) + tap(uv - float2(2.0 * d.x, 0)));
    if (Step.z > 0.5)
    {
        float bright = peak(rgb);
        rgb *= (0.02 + 0.98 * smoothstep(0.32, 1.45, bright)) * min(1.0, 12.0 / max(0.01, bright));
    }
    return float4(rgb, 1.0);
}

float4 BloomExpandPs(Screen i) : SV_TARGET
{
    float2 d = Step.xy * 0.72;
    float2 uv = i.uv;
    float3 rgb = tap(uv) * 4.0;
    rgb += 2.0 * (tap(uv + float2(d.x, 0)) + tap(uv - float2(d.x, 0))
        + tap(uv + float2(0, d.y)) + tap(uv - float2(0, d.y)));
    rgb += tap(uv + d) + tap(uv - d) + tap(uv + float2(d.x, -d.y)) + tap(uv + float2(-d.x, d.y));
    return float4(rgb * (0.81 / 16.0), 1.0);
}

float3 uncharted2Curve(float3 x)
{
    // Exact CCP EVE Online Uncharted 2 filmic tonemapper (`Tr2PPTonemappingEffect.js:120-162`)
    const float A = 0.125; // shoulderStrength
    const float B = 0.25;  // linearStrength
    const float C = 0.10;  // linearAngle
    const float D = 0.15;  // toeStrength
    const float E = 0.021; // toeNumerator
    const float F = 0.30;  // toeDenominator
    return ((x * (A * x + C * B) + D * E) / (x * (A * x + B) + D * F)) - E / F;
}

float3 filmic(float3 colour)
{
    float3 c = max(colour, 0.0) * 1.18;
    float3 curr = uncharted2Curve(c);
    float3 whiteScale = 1.0 / uncharted2Curve(float3(3.4, 3.4, 3.4));
    float3 v = saturate(curr * whiteScale);
    return pow(v, 1.0 / 2.2);
}

float4 FilmicGradePs(Screen i) : SV_TARGET
{
    float2 uv = i.uv;
    float2 q = uv - 0.5;
    float3 rgb = tap(uv);
    float3 soft = 0.25 * (tap(uv + float2(Size.x, 0)) + tap(uv - float2(Size.x, 0))
        + tap(uv + float2(0, Size.y)) + tap(uv - float2(0, Size.y)));
    rgb = max(rgb * 0.92, rgb + 0.24 * (rgb - soft));
    // Clean radial HDR bloom (no artificial horizontal streak smear on station beacons/billboards;
    // real EVE only puts anamorphic streaks on the sun via `BlueStreak` below!)
    float3 glow = PostBloom.SampleLevel(Film, uv, 0).rgb;
    rgb += glow * (Lens.y * 0.85);
    if (SolarUV.z > 0.0)
    {
        float2 offset = (uv - SolarUV.xy) * float2(Size.z / Size.w, 1.0);
        float vis = PostLensLight.SampleLevel(Film, uv, 0).z;
        float r = length(offset);
        float aureole = 0.002 / (0.028 + sq(r) * 3.0);
        float3 tint = Key.rgb / max(0.01, peak(Key.rgb));
        float extent = clamp(SolarUV.w * 6.7, 0.34, 1.21);
        float2 spikeUV = offset / extent + 0.5;
        float2 glassUV = offset / (extent * 1.63) + 0.5;
        float2 anamorphic = offset / float2(extent * 1.44, extent * 0.072) + 0.5;
        float3 image = CoronaStreaks.SampleLevel(Film, spikeUV, 0).rgb;
        float3 wash = FrontElement.SampleLevel(Film, glassUV, 0).rgb;
        float3 bar = BlueStreak.SampleLevel(Film, anamorphic, 0).rgb;
        float close = 1.0 - smoothstep(0.032, 0.151, Key.w);
        float3 rays = (bar * float3(0.49, 0.64, 0.91) * 0.61 + image * 0.75) * close;
        rays += tint * (image.b * 0.33 * close + 0.064 * wash + aureole * 0.47);
        rgb += rays * Sun.w * vis * SolarUV.z;
    }
    // Real EVE Online keeps the corners open and clear (very gentle 0.14 optical vignette)
    float falloff = 1.0 - 0.14 * dot(q, q);
    rgb = filmic(rgb * Lens.x * falloff);
    rgb += (interleaved(i.position.xy) - 0.5) / 255.0;
    return float4(rgb, 1.0);
}

float4 PresentPs(Screen i) : SV_TARGET
{
    float3 rgb = tap(i.uv);
    if (Step.z > 0.0)
        rgb = lerp(rgb, PostHistory.SampleLevel(Film, i.uv, 0).rgb, Step.z);
    return float4(rgb * Step.w, 1.0);
}
