// Copyright (C) 2026 the Coroq contributors.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// From Coroq 1.5.1 (`engine/shaders/by-hand/34fb51b8a0312e82.compute.hlsl`): the title's program written by hand, the
// same results with less work.
//
// Changed here: only how the program's views and constants are found. Coroq binds them as root parameters
// (its `.cbvs`, `.srvs`, `.tsrvs` and `.tuavs`); this file reads them through the lists of the title's
// tables, as the translation does (../README.md, "Descriptors").

#include "../view_heap_layout.hlsli"

ByteAddressBuffer tables : register(t252, space1);
ByteAddressBuffer shifts : register(t253, space1);

// A constant view's or raw view's bytes: in the heap view at `word << 4`, or a view of its own.
ByteAddressBuffer Bytes(uint word, bool constants, out uint at)
{
    bool inHeap = (word >> 31) != 0;
    at = inHeap ? word << 4 : constants ? 0u : shifts.Load(word << 2);
    return ResourceDescriptorHeap[min(inHeap ? HEAP_VIEW_SLOT : word, NULL_SLOT)];
}

cbuffer UserData : register(b0, space0) { uint4 ud[2]; };
static ByteAddressBuffer gatherCb; static uint gatherCbAt;
static ByteAddressBuffer sceneCb; static uint sceneCbAt;
static ByteAddressBuffer cameraCb; static uint cameraCbAt;
static ByteAddressBuffer pastCb; static uint pastCbAt;

static ByteAddressBuffer viewBuf; static uint viewBufAt;
static ByteAddressBuffer pastExposureBuf; static uint pastExposureBufAt;
static ByteAddressBuffer exposureBuf; static uint exposureBufAt;

static Texture2D<float4> pastCoatTex;
static Texture2D<float4> pastLightTex;
static Texture2D<float4> pastGlossTex;
static Texture2D<float4> toneTex;
static Texture2D<float4> coarseTex;
static Texture2D<float4> pastNormalTex;
static Texture2D<uint4> holeTex;
static Texture2D<uint4> kindTex;
static Texture2D<float4> motionTex;
static Texture2D<float4> depthTex;
static Texture2D<float4> pastDepthTex;
static Texture2D<float4> normalTex;
static Texture2D<float4> glossTex;
static Texture2D<float4> pastNoteTex;
static Texture2D<uint4> openTex;
static Texture2D<uint4> markTex;
static Texture2D<uint4> pastDistanceTex;
static Texture2D<float4> coatTex;
static Texture2D<uint4> distanceTex;
static Texture2D<float4> lightTex;

static RWTexture2D<float4> glossPackedOut;
static RWTexture2D<float4> glossOut;
static RWTexture2D<float4> depthOut;
static RWTexture2D<float4> normalOut;
static RWTexture2D<float4> noteOut;
static RWTexture2D<float4> coatPackedOut;
static RWTexture2D<float4> coatKeptOut;
static RWTexture2D<float4> coatOut;
static RWTexture2D<float4> lightOut;
static RWTexture2D<float4> lightPackedOut;
static RWTexture2D<float4> distanceOut;

SamplerState nearSamp : register(s0, space0);
SamplerState softSamp : register(s1, space0);

#define NOTHING float4(0.0, 0.0, 0.0, 0.0)


#define VIEW(o) (viewBufAt + (o))
#define PAST_EXPOSURE(o) (pastExposureBufAt + (o))
#define EXPOSURE(o) (exposureBufAt + (o))

float4 Gather(uint row) { return asfloat((gatherCb.Load4(gatherCbAt + ((row) << 4)))); }
float4 Past(uint row) { return asfloat((pastCb.Load4(pastCbAt + ((row) << 4)))); }

struct Eye
{
    float4 a;
    float4 b;
    float3 c;
};

struct Four
{
    float4 r;
    float4 g;
    float4 b;
};

float3 Ray(Eye e, float x, float y)
{
    return float3(mad(e.a.z, x, mad(e.a.w, y, e.b.x)), mad(e.b.y, x, mad(e.b.z, y, e.b.w)), mad(e.c.x, x, mad(y, e.c.y, e.c.z)));
}

float3 Unfold(uint bits)
{
    float x = mad(0.000488400517, float(bits & 4095), -1.0);
    float y = mad(0.000488400517, float((bits >> 12) & 4095), -1.0);
    float z = (1.0 - abs(x)) - abs(y);
    float t = saturate(-z);
    y = (y >= 0.0 ? -t : t) + y;
    x = (x >= 0.0 ? -t : t) + x;
    float k = rsqrt(mad(z, z, mad(x, x, y * y)));
    return float3(x * k, y * k, k * z);
}

float3 Direction(float4 texel)
{
    return Unfold((uint(255.0 * texel.y) << 8 | uint(255.0 * texel.x)) | uint(255.0 * texel.z) << 16);
}

float Inverse(float x)
{
    uint bits = asuint(x);
    uint base = (252 - ((bits >> 23) & 255)) << 23;
    int m = int((bits & 8388607) | 8388608);
    int q = min(max(int((asuint(1.0 / x) & 2147483647) - base), 8388609), 16777216);
    q -= (((m * q) >> 11) * (q >> 11) + 16777216) >> 25;
    int left = (m * q) << 1;
    return asfloat(base + uint((q - (left > m ? 1 : 0)) + (left < -m ? 1 : 0)));
}

float Luma(float3 c) { return mad(0.0720999986, c.z, mad(0.212500006, c.x, 0.715399981 * c.y)); }

Four Around(Texture2D<float4> from, float2 corner)
{
    Four f;
    f.r = from.GatherRed(softSamp, corner);
    f.g = from.GatherGreen(softSamp, corner);
    f.b = from.GatherBlue(softSamp, corner);
    return f;
}

float Mix(float4 c, float4 w) { return mad(c.x, w.x, mad(c.y, w.y, mad(c.w, w.w, c.z * w.z))); }

float3 Blend(Four f, float4 w) { return float3(Mix(f.r, w), Mix(f.g, w), Mix(f.b, w)); }

float3 Times(float k, float3 c) { return select(or(k == 0.0, c == 0.0), 0.0, k * c); }

float Bend(float x) { return 1.0 < x ? sqrt(x) : x; }

float Follow(float past, float now, float amount)
{
    now = Bend(now);
    float x = mad(Bend(past) - now, amount, now);
    return 1.0 < x ? x * x : x;
}

float4 Packed(float3 c)
{
    c = min(max(c, 0.0), 65408.0);
    float e = asfloat(2139095040 & (125845504 + asuint(max(max(max(1.52587891e-05, c.x), c.y), c.z))));
    return asfloat((asuint(e + c.z) << 18 | ((asuint(e) << 4) + 268435456)) | asuint(e + c.y) << 9 | (511 & asuint(e + c.x))).xxxx;
}

float3 Spread(uint bits)
{
    return saturate(float3(0.0158730168 * float(bits & 63), 0.0322580636 * float((bits >> 6) & 31), 0.0322580636 * float((bits >> 11) & 31)));
}

void Bind()
{
    gatherCb = Bytes(tables.Load(((ud[1].y >> 5) << 2) + 112u), true, gatherCbAt);
    sceneCb = Bytes(tables.Load(((ud[1].x >> 5) << 2) + 480u), true, sceneCbAt);
    cameraCb = Bytes(tables.Load(((ud[1].x >> 5) << 2) + 492u), true, cameraCbAt);
    pastCb = Bytes(tables.Load(((ud[1].y >> 5) << 2) + 108u), true, pastCbAt);
    viewBuf = Bytes(tables.Load(((ud[1].y >> 5) << 2) + 0u), false, viewBufAt);
    pastExposureBuf = Bytes(tables.Load(((ud[1].x >> 5) << 2) + 152u), false, pastExposureBufAt);
    exposureBuf = Bytes(tables.Load(((ud[1].x >> 5) << 2) + 92u), false, exposureBufAt);
    pastCoatTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 20u), NULL_SLOT)];
    pastLightTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 36u), NULL_SLOT)];
    pastGlossTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 52u), NULL_SLOT)];
    toneTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].x >> 5) << 2) + 320u), NULL_SLOT)];
    coarseTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 28u), NULL_SLOT)];
    pastNormalTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 56u), NULL_SLOT)];
    holeTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].x >> 5) << 2) + 224u), NULL_SLOT)];
    kindTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].x >> 5) << 2) + 232u), NULL_SLOT)];
    motionTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].x >> 5) << 2) + 260u), NULL_SLOT)];
    depthTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].x >> 5) << 2) + 344u), NULL_SLOT)];
    pastDepthTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 4u), NULL_SLOT)];
    normalTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 8u), NULL_SLOT)];
    glossTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 12u), NULL_SLOT)];
    pastNoteTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 16u), NULL_SLOT)];
    openTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 24u), NULL_SLOT)];
    markTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 32u), NULL_SLOT)];
    pastDistanceTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 40u), NULL_SLOT)];
    coatTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 44u), NULL_SLOT)];
    distanceTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 48u), NULL_SLOT)];
    lightTex = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 60u), NULL_SLOT)];
    glossPackedOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 80u), NULL_SLOT)];
    glossOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 84u), NULL_SLOT)];
    depthOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 64u), NULL_SLOT)];
    normalOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 72u), NULL_SLOT)];
    noteOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 68u), NULL_SLOT)];
    coatPackedOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 76u), NULL_SLOT)];
    coatKeptOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 96u), NULL_SLOT)];
    coatOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 100u), NULL_SLOT)];
    lightOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 88u), NULL_SLOT)];
    lightPackedOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 92u), NULL_SLOT)];
    distanceOut = ResourceDescriptorHeap[min(tables.Load(((ud[1].y >> 5) << 2) + 104u), NULL_SLOT)];
}

[numthreads(8, 4, 1)]
void main(uint3 group : SV_GroupID, uint3 local : SV_GroupThreadID)
{
    Bind();
    uint2 pixel = uint2((group.x << 3) + local.x, (group.y << 2) + local.y);
    float4 screen = Gather(1);
    float2 at = float2(pixel);
    float2 uv = saturate(screen.zw * (0.5 + at));
    uint2 grid;
    motionTex.GetDimensions(grid.x, grid.y);
    Eye eye;
    eye.a = asfloat(viewBuf.Load4(VIEW(8)));
    eye.b = asfloat(viewBuf.Load4(VIEW(24)));
    eye.c = asfloat(viewBuf.Load3(VIEW(40)));
    float2 push = asfloat(viewBuf.Load2(VIEW(76)));
    float2 exposure = asfloat(exposureBuf.Load2(EXPOSURE(0)));
    float pastExposure = asfloat(pastExposureBuf.Load(PAST_EXPOSURE(0)));
    float depth = depthTex.Load(int3(pixel, 0)).x;
    uint hole = holeTex.Load(int3(pixel >> 4, 0)).x;
    float4 texel = normalTex.Load(int3(pixel, 0));
    uint open = openTex.Load(int3(pixel, 0)).x;
    uint kinds = kindTex.Load(int3(pixel, 0)).y;
    uint marks = markTex.Load(int3(pixel, 0)).y;
    float3 light = lightTex.Load(int3(pixel, 0)).xyz;
    uint far = distanceTex.Load(int3(pixel >> 1, 0)).x;
    float2 motion = motionTex.SampleLevel(nearSamp, uv + 0.001953125 / float2(max(grid, 1)), 0.0).xy;

    if (or(screen.y + -1.0 < at.y, screen.x + -1.0 < at.x))
        return;
    if (or(depth == 0.0, and(and((cameraCb.Load4(cameraCbAt + ((157) << 4))).w != 0, (cameraCb.Load4(cameraCbAt + ((157) << 4))).z != 0), hole != 0))) {
        if ((gatherCb.Load4(gatherCbAt + ((2) << 4))).w == 0) {
            lightOut[pixel] = NOTHING;
            glossOut[pixel] = NOTHING;
        } else {
            lightPackedOut[pixel] = NOTHING;
            glossPackedOut[pixel] = NOTHING;
        }
        depthOut[pixel] = asfloat(viewBuf.Load(VIEW(56))).xxxx;
        normalOut[pixel] = NOTHING;
        return;
    }

    float2 from = mad(push, motion, uv);
    float2 there = float2(mad(from.x, 2.0, -1.0), mad(from.y, -2.0, 1.0));
    float2 cell = mad(screen.xy, from, -0.5);
    float2 corner = screen.zw * (1.0 + floor(cell));
    bool followed = (gatherCb.Load4(gatherCbAt + ((2) << 4))).x != 0 && abs(there.x) < 1.0 && abs(there.y) < 1.0;
    float4 was;
    float4 wasX;
    float4 wasY;
    uint4 notes;
    Four before;
    float4 coarseZ;
    float4 coarseV;
    uint wasFar = far;
    if (followed) {
        was = abs(pastDepthTex.GatherRed(nearSamp, corner));
        wasX = pastNormalTex.GatherRed(nearSamp, corner);
        wasY = pastNormalTex.GatherGreen(nearSamp, corner);
        notes = asuint(pastNoteTex.GatherRed(nearSamp, corner));
        before = Around(pastLightTex, corner);
        coarseZ = coarseTex.GatherGreen(softSamp, uv);
        coarseV = coarseTex.GatherRed(softSamp, uv);
        wasFar = pastDistanceTex.Load(int3(uint2(round(0.5 * cell)), 0)).x;
    }

    float z = eye.a.x * (1.0 / ((eye.a.y + 1.0) - depth));
    float3 pos = z * Ray(eye, mad(uv.x, 2.0, -1.0), mad(uv.y, -2.0, 1.0));
    float3 n = Direction(texel);
    bool held = (kinds & 3) == 1;
    bool lent = held || (kinds & 7) == 2;
    uint kind = held ? 1 : lent ? 2 : ((kinds >> 6) & 1) != 0 || (kinds & 7) == 3 ? 3 : 0;
    light = exposure.x * light;

    float4 share = 0.0;
    float amount = 0.0;
    float hold = 1.0;
    float deepest = 0.0;
    int count = 1;
    if (followed) {
        float3 clip = Past(29).xyw + mad(Past(28).xyw, pos.z, mad(Past(27).xyw, pos.y, Past(26).xyw * pos.x));
        float w = 1.0 / clip.z;
        float slipX = mad(-0.5, clip.x * w, -0.5 + from.x);
        float slipY = from.y - mad(clip.y * w, -0.5, 0.5);
        float moved = sqrt(mad(slipY, slipY, slipX * slipX));
        float swift = saturate(999.999939 * moved);
        float4 edge = Gather(16);
        float4 rule = Gather(8);
        float reach = 0.5 < swift ? edge.z : Gather(7).w;
        float slack = rule.w * saturate(250.0 * moved);

        float2 f = min(frac(cell), 0.99999994);
        float2 g = 1.0 - f;
        int2 first = int2(cell);
        int2 last = int2(screen.xy + -1.0);
        bool2 here = first < last;
        bool2 next = first + 1 < last;
        bool4 found = and(was != 0.0, bool4(and(here.x, next.y), and(next.x, next.y), and(next.x, here.y), and(here.x, here.y)));

        float unit = 1.0 / max(9.99999975e-06, z);
        float4 gap = was - z;
        float4 off = min(abs(gap), abs(edge.w + gap)) * unit;
        bool4 good = and(found, (notes >> 6) == kind);
        float alike = 1.0;
        if (0.0 < rule.w) {
            float4 x = mad(wasX, 2.0, -1.0);
            float4 y = mad(wasY, 2.0, -1.0);
            float4 h = (1.0 - abs(x)) - abs(y);
            float4 t = saturate(-h);
            y = select(y >= 0.0, -t, t) + y;
            x = select(x >= 0.0, -t, t) + x;
            float4 k = rsqrt(mad(h, h, mad(x, x, y * y)));
            float4 facing = mad(k * h, n.z, mad(x * k, n.x, (y * k) * n.y));
            good = and(good, !(0.75 > facing));
            if (lent) {
                float4 near = select(found, saturate(100.0 * ((0.00999999978 - slack) + facing)), 0.0);
                alike = max(max(near.x, near.y), max(near.z, near.w));
            }
        }
        float4 keep = select(good, 1.0 - saturate(off * reach), 0.0);
        share = float4(g.x * f.y, f.y * f.x, g.y * f.x, g.y * g.x);
        float4 part = share * keep;
        float whole = mad(share.y, keep.y, mad(share.x, keep.x, mad(share.z, keep.z, part.w)));
        float per = 0.0 < whole ? Inverse(whole) : 0.0;
        float4 fresh = mad(saturate(64.0 * off), -0.5 * swift, 1.0);
        float fade = mad(fresh.y, part.y, mad(fresh.x, part.x, mad(fresh.z, part.z, fresh.w * part.w)));
        float4 seen = float4(notes & 15);
        float shots = mad(part.y, seen.y, mad(part.x, seen.x, mad(part.z, seen.z, part.w * seen.w)));
        count = int(mad(shots, per, 0.5)) + 1;
        fade = 0.0 < whole ? (fade * per) * alike : 1.0;
        share = part * per;
        float3 past = pastExposure * Blend(before, share);

        if (0.0 < Gather(13).w && 0.0 < whole && (open & 128) == 0 && (kinds & 7) != 5 && (kinds & 23) != 3) {
            float3 coarse = Gather(32).xyz;
            float2 c = min(frac(mad(coarse.xy, uv, -0.5)), 0.99999994);
            float2 d = 1.0 - c;
            float4 level = select(0.0500000007 > abs(coarseZ - z) * (1.0 / max(0.00100000005, z)), 1.0, 0.0);
            float4 q = float4((c.y * level.x) * d.x, (c.x * level.y) * c.y, (c.x * level.z) * d.y, (d.x * level.w) * d.y);
            float sum = (q.x + q.y) + (q.z + q.w);
            float clear = 0.0 < sum ? saturate(mad(coarseV.z, q.z, mad(coarseV.w, q.w, mad(coarseV.x, q.x, coarseV.y * q.y))) * (1.0 / sum)) : 1.0;
            clear = clear * clear;
            clear = clear * clear;
            float rough = 0.142857149 * float((open >> 4) & 7);
            float4 wasRough = 0.333333343 * float4((notes >> 4) & 3);
            float2 span = Gather(11).zw;
            float k = 1.0 / (span.x - span.y);
            k = isinf(k) ? abs(k) : k;
            float turn = saturate(k * (abs(rough - mad(wasRough.x, share.x, mad(wasRough.y, share.y, mad(wasRough.w, share.w, wasRough.z * share.z)))) - span.y));
            fade = ((clear * fade) * turn) * mad(coarse.z, -1.0 + rough, 1.0);
        }

        float steady = 0.0666666701 * float(15 & open);
        if (lent && 0.0 < Gather(25).x)
            steady = mad(Gather(25).y, 1.0 - steady, steady);
        float pace = Gather(30).z;
        count = min(int(max(1.0, pace * ((16.0 * fade) * steady))), count);
        amount = 1.0 - 1.0 / float(min(int(lent ? (gatherCb.Load4(gatherCbAt + ((8) << 4))).z : (gatherCb.Load4(gatherCbAt + ((8) << 4))).y), count));
        hold = pace * steady;
        light = float3(Follow(past.x, light.x, amount), Follow(past.y, light.y, amount), Follow(past.z, light.z, amount));
        deepest = -max(max(max(was.w, was.z), was.x), was.y);
    }

    if ((gatherCb.Load4(gatherCbAt + ((2) << 4))).w == 0)
        lightOut[pixel] = float4(exposure.y * light, 0.0);
    else
        lightPackedOut[pixel] = Packed(exposure.y * light);

    depthOut[pixel] = ((marks & 4) != 0 ? -z : z).xxxx;
    float fold = 1.0 / ((abs(n.y) + abs(n.x)) + abs(n.z));
    float over = saturate(n.z * -fold);
    normalOut[pixel] = float4(mad(mad(n.x, fold, n.x >= 0.0 ? over : -over), 0.5, 0.5), mad(mad(n.y, fold, n.y >= 0.0 ? over : -over), 0.5, 0.5), 0.0, 0.0);
    noteOut[pixel] = asfloat((kind << 6 | uint(0.428571463 * float((open >> 4) & 7)) << 4) | uint(min(15, count))).xxxx;

    if ((marks & 12) != 0) {
        float tone = toneTex.Load(int3(0, 0, 0)).x;
        float3 coat = 0.0;
        float3 gloss = 0.0;
        Four coats = (Four)0;
        Four glosses = (Four)0;
        if ((marks & 4) != 0) {
            coat = coatTex.Load(int3(pixel, 0)).xyz;
            if (0.0 < amount)
                coats = Around(pastCoatTex, corner);
        }
        if ((marks & 8) != 0) {
            gloss = glossTex.Load(int3(pixel, 0)).xyz;
            if (0.0 < amount)
                glosses = Around(pastGlossTex, corner);
        }
        tone = asfloat((sceneCb.Load4(sceneCbAt + ((9) << 4))).x) * tone;
        float3 back = deepest * float3(mad(Gather(21).x, there.x, mad(Gather(21).y, there.y, Gather(21).z)), mad(Gather(22).x, there.x, mad(Gather(22).y, there.y, Gather(22).z)), mad(Gather(23).x, there.x, mad(Gather(23).y, there.y, Gather(23).z)));
        float k = rsqrt(mad(pos.z, pos.z, mad(pos.y, pos.y, pos.x * pos.x)));
        float m = rsqrt(mad(back.z, back.z, mad(back.x, back.x, back.y * back.y)));
        float same = mad(-(k * pos.z), m * back.z, mad(k * -pos.x, m * back.x, -((k * pos.y) * (m * back.y))));
        float blend = (amount * hold) * saturate(200.000198 * (-0.995000005 + same));
        if ((marks & 4) != 0) {
            float3 c = exposure.x * coat;
            c = Times(1.0 / mad(tone, Luma(c), 1.0), c);
            if (0.0 < amount) {
                float3 past = pastExposure * Blend(coats, share);
                c = mad(mad(past, 1.0 / mad(Luma(past), tone, 1.0), -c), blend, c);
            }
            c = exposure.y * Times(1.0 / mad(-Luma(c), tone, 1.0), c);
            if ((sceneCb.Load4(sceneCbAt + ((42) << 4))).x == 0)
                coatOut[pixel] = float4(c, 0.0);
            else
                coatPackedOut[pixel] = Packed(c);
            coatKeptOut[pixel] = float4(c, 0.0);
        }
        if ((marks & 8) != 0) {
            float3 c = exposure.x * gloss;
            if (0.0 < amount) {
                float4 w = select(0.0 < (glosses.g + glosses.r) + glosses.b, share, 0.0);
                float3 past = (1.0 / ((w.w + w.z) + (w.x + w.y))) * Blend(glosses, w);
                c = Times(1.0 / mad(tone, Luma(c), 1.0), c);
                if (0.0 < past.x || 0.0 < past.y || 0.0 < past.z) {
                    past = pastExposure * past;
                    c = mad(mad(past, 1.0 / mad(Luma(past), tone, 1.0), -c), blend, c);
                }
                c = Times(1.0 / mad(-Luma(c), tone, 1.0), c);
            }
            if ((sceneCb.Load4(sceneCbAt + ((42) << 4))).x == 0)
                glossOut[pixel] = float4(exposure.y * c, 0.0);
            else
                glossPackedOut[pixel] = Packed(exposure.y * c);
        }
    }
    if ((marks & 8) == 0) {
        if ((sceneCb.Load4(sceneCbAt + ((42) << 4))).x == 0)
            glossOut[pixel] = NOTHING;
        else
            glossPackedOut[pixel] = NOTHING;
    }

    if (((pixel.x | pixel.y) & 1) == 0) {
        float3 d = Spread(far);
        d = saturate(mad(Spread(wasFar) - d, amount, d));
        distanceOut[(pixel + 1) >> 1] = asfloat((uint(31.0 * d.y) << 6 | uint(63.0 * d.x)) | uint(31.0 * d.z) << 11).xxxx;
    }
}
