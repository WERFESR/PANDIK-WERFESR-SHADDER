//! The glass of the panels in `cam`, drawn by the card at every present.
//!
//! What lies behind a panel is copied out of the frame, made a quarter as large and blurred; then one triangle draws
//! the whole panel: its shadow, for each pane the blurred frame seen through it (bent at its edge as a thick rounded
//! pane bends it, each colour a little differently), a dark tint that grows where the frame is bright so that white
//! words stay readable, the light on its edge, and the words themselves. It costs nothing while no panel shows.
//!
//! The selection glides: a shape with a number ([`Shape::glides`]) goes from where it was to where it is now.
//!
//! Like `cam`, this file knows nothing of the engine it is built into.

use std::mem::ManuallyDrop;
use std::sync::{Arc, Once, OnceLock};
use std::time::Instant;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::{Error, PCSTR, Result, s};

use super::cam::{Scene, Shape};

const SOURCE: &str = r#"
#define MOST 24
struct Piece { float4 at; float4 tint; float4 how; }; // how: round, bends, rim, lifts
cbuffer Panel : register(b0) {
    float4 panel;  // left, top, width, height in the frame
    float4 copied; // the same of what was copied out of it
    float4 more;   // how much of it is there, its size, texels a unit, white in HDR (nits; 0: no HDR)
    float4 count;
    Piece pieces[MOST];
};
cbuffer Step : register(b1) { float4 step_; };
Texture2D<float4> behind : register(t0);
Texture2D<float4> blurred : register(t1);
Texture2D<float4> words : register(t2);
SamplerState smooth : register(s0);

struct Corner { float4 at : SV_Position; float2 uv : TEXCOORD0; };
Corner corner(uint i : SV_VertexID) {
    Corner c;
    c.uv = float2(float(i & 1), float(i >> 1)) * 2.0;
    c.at = float4(c.uv.x * 2.0 - 1.0, 1.0 - c.uv.y * 2.0, 0.0, 1.0);
    return c;
}

// A quarter as large: sixteen texels, four by four.
float4 smaller(Corner c) : SV_Target {
    float2 t = step_.xy;
    return 0.25 * (behind.Sample(smooth, c.uv + t * float2(-1, -1)) + behind.Sample(smooth, c.uv + t * float2(1, -1))
                 + behind.Sample(smooth, c.uv + t * float2(-1, 1)) + behind.Sample(smooth, c.uv + t * float2(1, 1)));
}

// One way of a Gauss of nine texels and as many between them.
float4 softer(Corner c) : SV_Target {
    static const float far[5] = { 0.0, 1.4584295, 3.4039848, 5.3518057, 7.3029407 };
    static const float much[5] = { 0.0797, 0.1547, 0.1336, 0.1020, 0.0688 };
    float4 sum = behind.Sample(smooth, c.uv) * much[0];
    float all = much[0];
    for (int i = 1; i < 5; i++) {
        float2 o = step_.xy * far[i];
        sum += (behind.Sample(smooth, c.uv + o) + behind.Sample(smooth, c.uv - o)) * much[i];
        all += 2.0 * much[i];
    }
    return sum / all;
}

float3 to_pq(float3 nits) {
    float3 p = pow(saturate(nits / 10000.0), 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p), 78.84375);
}

// A colour of ours as the frame has its colours.
float3 coded(float3 c) {
    float3 l = pow(saturate(c), 2.2);
    float3 wide = float3(dot(l, float3(0.6274039, 0.3292830, 0.0433131)), dot(l, float3(0.0690973, 0.9195404, 0.0113623)),
                         dot(l, float3(0.0163914, 0.0880133, 0.8955953)));
    return more.w > 0.0 ? to_pq(wide * more.w) : c;
}

float outside(float2 p, float4 at, float r) {
    float2 h = at.zw * 0.5;
    float2 q = abs(p - at.xy - h) - (h - r);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float2 outward(float2 p, float4 at, float r) {
    float2 h = at.zw * 0.5, d = p - at.xy - h;
    float2 q = abs(d) - (h - r);
    float2 n = (q.x > 0.0 && q.y > 0.0) ? normalize(q) : (q.x > q.y ? float2(1, 0) : float2(0, 1));
    return n * float2(d.x < 0.0 ? -1.0 : 1.0, d.y < 0.0 ? -1.0 : 1.0);
}

float2 place(float2 p) { return (p + panel.xy - copied.xy) / copied.zw; }

// The frame through a pane, `d` inside of its edge.
float3 through(float2 p, float d, float2 n, float wide) {
    float t = saturate(d / wide), u = 1.0 - t;
    float high = pow(max(1.0 - u * u * u * u, 1e-4), 0.25);
    float slope = min(u * u * u / max(high * high * high, 1e-3), 5.0);
    float3 r = refract(float3(0, 0, -1), normalize(float3(n * slope, 1.0)), 1.0 / 1.5);
    float2 off = r.xy / max(-r.z, 0.25) * wide * (0.55 + high);
    float clear = 0.62 * smoothstep(0.0, 1.0, u);
    float3 c;
    c.r = lerp(blurred.SampleLevel(smooth, place(p + off * 0.92), 0).r, behind.SampleLevel(smooth, place(p + off * 0.92), 0).r, clear);
    c.g = lerp(blurred.SampleLevel(smooth, place(p + off), 0).g, behind.SampleLevel(smooth, place(p + off), 0).g, clear);
    c.b = lerp(blurred.SampleLevel(smooth, place(p + off * 1.08), 0).b, behind.SampleLevel(smooth, place(p + off * 1.08), 0).b, clear);
    return c;
}

float bright(float3 c) { return dot(c, float3(0.2627, 0.678, 0.0593)); }

float4 glass(Corner c) : SV_Target {
    float unit = more.z;
    float2 middle = panel.zw * 0.5;
    float2 p = (c.uv * panel.zw - middle) / more.y + middle;
    float3 frame = behind.SampleLevel(smooth, (c.uv * panel.zw + panel.xy - copied.xy) / copied.zw, 0).rgb;
    float3 colour = frame;
    int n = (int)count.x;
    // What the panes keep the light from.
    float dark = 0.0;
    for (int i = 0; i < n; i++) {
        Piece g = pieces[i];
        if (g.how.w > 0.0) {
            float d = max(outside(p - float2(0.0, 10.0 * unit), g.at, g.how.x), 0.0) / (26.0 * unit);
            dark = max(dark, 0.40 * exp(-d * d * 1.6 - d));
        }
    }
    colour *= 1.0 - dark;
    static const float2 light = float2(-0.5547, -0.8321);
    for (int j = 0; j < n; j++) {
        Piece g = pieces[j];
        float d = -outside(p, g.at, g.how.x);
        float there = saturate(d + 0.5);
        if (there <= 0.0) continue;
        float2 o = outward(p, g.at, g.how.x);
        float3 own = colour;
        float much = g.tint.a;
        if (g.how.y > 0.0) {
            own = through(p, max(d, 0.0), o, g.how.y);
            float l = bright(own);
            own = max(lerp(l.xxx, own, 1.30), 0.0);
            float white = more.w > 0.0 ? 0.58 : 1.0;
            much += 0.26 * smoothstep(0.30, 0.95, l / white);
        }
        own = lerp(own, coded(g.tint.rgb), much);
        // Its edge catches the light from above, and on the far side what went through it.
        float f = dot(o, light);
        float line_ = saturate(1.0 - abs(d - 0.75 * unit) / (1.05 * unit));
        float shine = line_ * (0.13 + 0.72 * pow(saturate(f), 2.0) + 0.38 * pow(saturate(-f), 2.6));
        shine += exp(-max(d, 0.0) / (7.0 * unit)) * (0.11 * saturate(f) + 0.06 * saturate(-f));
        own = lerp(own, coded(float3(1, 1, 1)), saturate(shine * g.how.z));
        colour = lerp(colour, own, there);
    }
    float4 w = words.SampleLevel(smooth, p / panel.zw, 0);
    if (w.a > 0.0 && all(p >= 0.0) && all(p <= panel.zw)) colour = lerp(colour, coded(w.rgb / w.a), w.a);
    // (Half a step of noise: the blurred frame has no steps of its own to hide those of eight bits.)
    float noise = frac(52.9829189 * frac(dot(c.at.xy, float2(0.06711056, 0.00583715)))) - 0.5;
    return float4(lerp(frame, colour + noise / 255.0, more.x), 1.0);
}
"#;

/// Compiles a program: its source, where it begins, and what for.
pub type Compile = fn(&str, PCSTR, PCSTR) -> Result<Vec<u8>>;

/// The programs, compiled.
pub struct Programs {
    vertex: Vec<u8>,
    smaller: Vec<u8>,
    softer: Vec<u8>,
    glass: Vec<u8>,
}

impl Programs {
    pub fn new(compile: Compile) -> Result<Programs> {
        let pixel = |entry| compile(SOURCE, entry, s!("ps_5_1"));
        Ok(Programs { vertex: compile(SOURCE, s!("corner"), s!("vs_5_1"))?, smaller: pixel(s!("smaller"))?, softer: pixel(s!("softer"))?, glass: pixel(s!("glass"))? })
    }
}

static PROGRAMS: OnceLock<Result<Programs>> = OnceLock::new();

/// The programs, once they are there. Whoever asks first has them compiled on a thread of its own, which takes a good part of a second: no present
/// waits for it, a panel comes up that much later.
pub fn programs(compile: Compile) -> Option<std::result::Result<&'static Programs, Error>> {
    static ASKED: Once = Once::new();
    ASKED.call_once(|| {
        let made = move || _ = PROGRAMS.get_or_init(|| Programs::new(compile));
        if std::thread::Builder::new().name("glass-programs".into()).spawn(made).is_err() {
            made();
        }
    });
    PROGRAMS.get().map(|made| made.as_ref().map_err(Clone::clone))
}

/// Shapes a panel can have, and what the card is told about a panel.
const MOST: usize = 24;
const TOLD: usize = (4 + 3 * MOST) * 16;
/// So many presents may be on their way.
const TURNS: usize = 24;
const VIEWS: usize = 8;
/// Texels copied around the panel: what its edges bend into view.
const AROUND: i32 = 24;
const BLURS_IN: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;

/// What a panel is drawn over.
pub struct Onto<'a> {
    pub frame: &'a ID3D12Resource,
    pub target: D3D12_CPU_DESCRIPTOR_HANDLE,
    pub format: DXGI_FORMAT,
    pub size: [u32; 2],
    /// The frame is for a screen in HDR (PQ), where white has so many nits.
    pub white: Option<f32>,
}

/// The textures the frame goes through.
struct Between {
    size: [u32; 2],
    format: DXGI_FORMAT,
    copy: ID3D12Resource,
    small: [ID3D12Resource; 2],
}

struct Words {
    of: Arc<Scene>,
    texture: ID3D12Resource,
    /// Until it was copied.
    upload: Option<(ID3D12Resource, D3D12_PLACED_SUBRESOURCE_FOOTPRINT)>,
}

struct Glide {
    number: u8,
    at: [f32; 4],
}

pub struct Glass {
    device: ID3D12Device,
    root: ID3D12RootSignature,
    programs: &'static Programs,
    smaller: ID3D12PipelineState,
    softer: ID3D12PipelineState,
    drawn: Vec<(DXGI_FORMAT, ID3D12PipelineState)>,
    views: ID3D12DescriptorHeap,
    view: usize,
    targets: ID3D12DescriptorHeap,
    target: usize,
    told: ID3D12Resource,
    at: *mut u8,
    turn: usize,
    between: Option<Between>,
    words: Option<Words>,
    glides: Vec<Glide>,
    /// The number of the opening that is drawn, and since when.
    opening: u64,
    opened: Instant,
    last: Instant,
}

// SAFETY: D3D12's objects are free-threaded, and `at` is the buffer's own memory, written by whoever has the glass.
unsafe impl Send for Glass {}

fn buffer(size: u64) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    }
}

fn picture(size: [u32; 2], format: DXGI_FORMAT, flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: flags,
        ..Default::default()
    }
}

fn made(device: &ID3D12Device, heap: D3D12_HEAP_TYPE, desc: &D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES) -> Result<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES { Type: heap, ..Default::default() };
    let mut resource = None;
    // SAFETY: a plain creation from descriptions that live for the call.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut resource)? };
    resource.ok_or_else(Error::empty)
}

/// Records that `resource` is used otherwise from here on.
fn turns(list: &ID3D12GraphicsCommandList, resource: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES) {
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                // SAFETY: a borrowed pointer, which the description never releases.
                pResource: unsafe { std::mem::transmute_copy(resource) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: from,
                StateAfter: to,
            }),
        },
    };
    // SAFETY: the caller's open list.
    unsafe { list.ResourceBarrier(&[barrier]) };
}

impl Glass {
    pub fn new(device: &ID3D12Device, programs: &'static Programs) -> Result<Glass> {
        let table = D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 3,
            OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
            ..Default::default()
        };
        let given = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_CBV,
                Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: 0, RegisterSpace: 0 } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 1, pDescriptorRanges: &table } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 1, RegisterSpace: 0, Num32BitValues: 4 } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
        ];
        let smooth = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MaxLOD: f32::MAX,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: given.len() as u32, pParameters: given.as_ptr(), NumStaticSamplers: 1, pStaticSamplers: &smooth, Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE };
        // SAFETY: descriptions that live for the calls; the blob's bytes are used before it goes.
        let root: ID3D12RootSignature = unsafe {
            let mut blob = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(Error::empty)?;
            device.CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()))?
        };
        let pipeline = |pixel: &[u8]| Self::pipeline(device, &root, &programs.vertex, pixel, BLURS_IN);
        let (smaller, softer) = (pipeline(&programs.smaller)?, pipeline(&programs.softer)?);
        let heap = |kind, n: usize, flags| D3D12_DESCRIPTOR_HEAP_DESC { Type: kind, NumDescriptors: n as u32, Flags: flags, NodeMask: 0 };
        let (views, targets): (ID3D12DescriptorHeap, ID3D12DescriptorHeap);
        // SAFETY: plain creations.
        unsafe {
            views = device.CreateDescriptorHeap(&heap(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, TURNS * VIEWS, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE))?;
            targets = device.CreateDescriptorHeap(&heap(D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 2, D3D12_DESCRIPTOR_HEAP_FLAG_NONE))?;
        }
        let told = made(device, D3D12_HEAP_TYPE_UPLOAD, &buffer((TURNS * TOLD.next_multiple_of(256)) as u64), D3D12_RESOURCE_STATE_GENERIC_READ)?;
        let mut at = std::ptr::null_mut();
        // SAFETY: it stays mapped as long as it lives; plain questions.
        let (view, target) = unsafe {
            told.Map(0, Some(&D3D12_RANGE::default()), Some(&mut at))?;
            (
                device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize,
                device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize,
            )
        };
        let now = Instant::now();
        Ok(Glass {
            device: device.clone(),
            root,
            programs,
            smaller,
            softer,
            drawn: Vec::new(),
            views,
            view,
            targets,
            target,
            told,
            at: at.cast(),
            turn: 0,
            between: None,
            words: None,
            glides: Vec::new(),
            opening: 0,
            opened: now,
            last: now,
        })
    }

    fn pipeline(device: &ID3D12Device, root: &ID3D12RootSignature, vertex: &[u8], pixel: &[u8], format: DXGI_FORMAT) -> Result<ID3D12PipelineState> {
        let code = |c: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: c.as_ptr().cast(), BytecodeLength: c.len() };
        let mut desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            // SAFETY: a borrowed pointer, which the description never releases.
            pRootSignature: unsafe { std::mem::transmute_copy(root) },
            VS: code(vertex),
            PS: code(pixel),
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC { FillMode: D3D12_FILL_MODE_SOLID, CullMode: D3D12_CULL_MODE_NONE, DepthClipEnable: true.into(), ..Default::default() },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        desc.RTVFormats[0] = format;
        desc.BlendState.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
        // SAFETY: a description that lives for the call.
        unsafe { device.CreateGraphicsPipelineState(&desc) }
    }

    /// The shapes where they are now, `since` seconds after they were last looked at.
    fn glided(&mut self, shapes: &[Shape], since: f32) -> Vec<Shape> {
        let near = 1.0 - (-since * 20.0).exp();
        self.glides.retain(|g| shapes.iter().any(|s| s.glides == g.number));
        shapes
            .iter()
            .take(MOST)
            .map(|&shape| {
                if shape.glides == 0 {
                    return shape;
                }
                let glide = match self.glides.iter_mut().find(|g| g.number == shape.glides) {
                    Some(glide) => glide,
                    None => {
                        self.glides.push(Glide { number: shape.glides, at: shape.at });
                        return shape;
                    }
                };
                for (at, to) in glide.at.iter_mut().zip(shape.at) {
                    *at += (to - *at) * near;
                    if (*at - to).abs() < 0.3 {
                        *at = to;
                    }
                }
                Shape { at: glide.at, ..shape }
            })
            .collect()
    }

    /// The texture with a panel's words; what was made before and is no longer needed goes to `kept`.
    fn worded(&mut self, scene: &Arc<Scene>, kept: &mut Vec<ID3D12Resource>) -> Result<()> {
        if self.words.as_ref().is_some_and(|w| Arc::ptr_eq(&w.of, scene)) {
            return Ok(());
        }
        let [width, height] = scene.size;
        let pitch = (width * 4).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
        let upload = made(&self.device, D3D12_HEAP_TYPE_UPLOAD, &buffer(u64::from(pitch) * u64::from(height)), D3D12_RESOURCE_STATE_GENERIC_READ)?;
        let mut at = std::ptr::null_mut();
        // SAFETY: as many rows as there is room for, each as long as a row of the texels.
        unsafe {
            upload.Map(0, Some(&D3D12_RANGE::default()), Some(&mut at))?;
            for (y, row) in scene.texels.chunks_exact(width as usize).enumerate() {
                std::ptr::copy_nonoverlapping(row.as_ptr().cast::<u8>(), at.cast::<u8>().add(y * pitch as usize), 4 * width as usize);
            }
            upload.Unmap(0, None);
        }
        let footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
            Offset: 0,
            Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_R8G8B8A8_UNORM, Width: width, Height: height, Depth: 1, RowPitch: pitch },
        };
        // (One of the same size takes the new words: the card is asked in order, and reads the old ones before.)
        let again = self.words.take().and_then(|w| {
            kept.extend(w.upload.map(|u| u.0));
            if w.of.size == scene.size { Some(w.texture) } else { kept.push(w.texture); None }
        });
        let texture = match again {
            Some(texture) => texture,
            None => made(&self.device, D3D12_HEAP_TYPE_DEFAULT, &picture(scene.size, DXGI_FORMAT_R8G8B8A8_UNORM, D3D12_RESOURCE_FLAG_NONE), D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)?,
        };
        self.words = Some(Words { of: scene.clone(), texture, upload: Some((upload, footprint)) });
        Ok(())
    }

    fn view(&self, slot: usize, of: &ID3D12Resource, format: DXGI_FORMAT) {
        let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
        };
        // SAFETY: a slot of our own heap, which no list on its way reads.
        unsafe {
            let at = self.views.GetCPUDescriptorHandleForHeapStart().ptr + slot * self.view;
            self.device.CreateShaderResourceView(of, Some(&desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: at });
        }
    }

    /// Draws `scene` with its upper left corner at `corner` of the frame; with another number of `opening` it comes up anew. `copies`: records that the frame is copied from (true), and that it is
    /// drawn into again (false). Gives back what must live until the list has run.
    ///
    /// # Safety
    /// An open list for drawing, the frame as a render target when it comes to this; the list's heaps, root signature, pipeline, targets, viewport
    /// and scissors are others afterwards.
    pub unsafe fn draw(&mut self, list: &ID3D12GraphicsCommandList, onto: &Onto, (scene, opening): (&Arc<Scene>, u64), corner: [i32; 2], copies: &dyn Fn(bool)) -> Result<Vec<ID3D12Resource>> {
        let mut kept = Vec::new();
        let now = Instant::now();
        if self.opening != opening {
            (self.opening, self.opened) = (opening, now);
            self.glides.clear();
        }
        let unit = scene.shapes.first().map_or(1.0, |s| s.bends / 26.0).max(0.4);
        self.worded(scene, &mut kept)?;
        let since = now.saturating_duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        let shapes = self.glided(&scene.shapes, since);

        // What is copied: the panel and a little around it, as far as the frame goes.
        let edge = |i: usize| {
            let from = (corner[i] - AROUND).clamp(0, onto.size[i] as i32);
            let to = (corner[i] + scene.size[i] as i32 + AROUND).clamp(0, onto.size[i] as i32);
            [from, to]
        };
        let [[left, right], [top, bottom]] = [edge(0), edge(1)];
        if right - left < 16 || bottom - top < 16 {
            return Ok(kept);
        }
        let size = [(right - left) as u32, (bottom - top) as u32];
        if self.between.as_ref().is_none_or(|b| (b.size, b.format) != (size, onto.format)) {
            let small = [size[0].div_ceil(4), size[1].div_ceil(4)];
            let target = || made(&self.device, D3D12_HEAP_TYPE_DEFAULT, &picture(small, BLURS_IN, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET), D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            let copy = made(&self.device, D3D12_HEAP_TYPE_DEFAULT, &picture(size, onto.format, D3D12_RESOURCE_FLAG_NONE), D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)?;
            let next = Between { size, format: onto.format, copy, small: [target()?, target()?] };
            if let Some(old) = self.between.replace(next) {
                kept.push(old.copy);
                kept.extend(old.small);
            }
        }
        let glass = match self.drawn.iter().find(|d| d.0 == onto.format) {
            Some(d) => d.1.clone(),
            None => {
                let made = Self::pipeline(&self.device, &self.root, &self.programs.vertex, &self.programs.glass, onto.format)?;
                self.drawn.push((onto.format, made.clone()));
                made
            }
        };
        let (Some(between), Some(words)) = (&self.between, &mut self.words) else { return Ok(kept) };
        let texture = words.texture.clone();
        let upload = words.upload.take();

        self.turn = (self.turn + 1) % TURNS;
        let slot = self.turn * VIEWS;
        // Three views each: for the first step, the second and the last.
        self.view(slot, &between.copy, onto.format);
        self.view(slot + 1, &between.small[0], BLURS_IN);
        self.view(slot + 2, &texture, DXGI_FORMAT_R8G8B8A8_UNORM);
        self.view(slot + 3, &between.small[1], BLURS_IN);
        self.view(slot + 4, &between.small[0], BLURS_IN);
        self.view(slot + 5, &texture, DXGI_FORMAT_R8G8B8A8_UNORM);

        // It comes up quickly, growing by a little.
        let open = (now.saturating_duration_since(self.opened).as_secs_f32() / 0.18).clamp(0.0, 1.0);
        let open = 1.0 - (1.0 - open).powi(3);
        let mut told = [[0f32; 4]; 4 + 3 * MOST];
        told[0] = [corner[0] as f32, corner[1] as f32, scene.size[0] as f32, scene.size[1] as f32];
        told[1] = [left as f32, top as f32, size[0] as f32, size[1] as f32];
        told[2] = [open, 0.965 + 0.035 * open, unit, onto.white.unwrap_or(0.0)];
        told[3] = [shapes.len() as f32, 0.0, 0.0, 0.0];
        for (i, s) in shapes.iter().enumerate() {
            told[4 + 3 * i] = s.at;
            told[5 + 3 * i] = s.tint;
            told[6 + 3 * i] = [s.round.min(s.at[2] / 2.0).min(s.at[3] / 2.0), s.bends, s.rim, f32::from(u8::from(s.lifts))];
        }
        let place = self.turn * TOLD.next_multiple_of(256);
        // SAFETY: this turn's part of the buffer, which no list on its way reads.
        unsafe { std::ptr::copy_nonoverlapping(told.as_ptr().cast::<u8>(), self.at.add(place), TOLD) };

        const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE;
        const COPIED: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COPY_DEST;
        const DRAWN: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_RENDER_TARGET;
        let whole = |of: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer, which the description never releases.
            pResource: unsafe { std::mem::transmute_copy(of) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        // SAFETY: the caller's open list; everything named lives until it has run (`kept`, and the glass itself, whose own objects are given to
        // `kept` when others take their place).
        unsafe {
            if let Some((upload, footprint)) = upload {
                turns(list, &texture, READ, COPIED);
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&upload),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint },
                };
                list.CopyTextureRegion(&whole(&texture), 0, 0, 0, &from, None);
                turns(list, &texture, COPIED, READ);
                kept.push(upload);
            }
            copies(true);
            turns(list, &between.copy, READ, COPIED);
            let part = D3D12_BOX { left: left as u32, top: top as u32, front: 0, right: right as u32, bottom: bottom as u32, back: 1 };
            list.CopyTextureRegion(&whole(&between.copy), 0, 0, 0, &whole(onto.frame), Some(&part));
            turns(list, &between.copy, COPIED, READ);
            copies(false);

            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetGraphicsRootSignature(&self.root);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.SetGraphicsRootConstantBufferView(0, self.told.GetGPUVirtualAddress() + place as u64);
            let first = self.views.GetGPUDescriptorHandleForHeapStart().ptr;
            let seen = |n: usize| D3D12_GPU_DESCRIPTOR_HANDLE { ptr: first + ((slot + n) * self.view) as u64 };
            let small = [size[0].div_ceil(4), size[1].div_ceil(4)];
            let rooms = self.targets.GetCPUDescriptorHandleForHeapStart().ptr;
            let room = |i: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rooms + i * self.target };
            let covers = |x: f32, y: f32, w: f32, h: f32| {
                list.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: x, TopLeftY: y, Width: w, Height: h, MinDepth: 0.0, MaxDepth: 1.0 }]);
            };
            // Smaller, softer one way, softer the other; twice, for a wide and even blur.
            covers(0.0, 0.0, small[0] as f32, small[1] as f32);
            list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: small[0] as i32, bottom: small[1] as i32 }]);
            let texel = small.map(|n| 1.0 / n as f32);
            let steps: [(&ID3D12PipelineState, usize, usize, [f32; 4]); 5] = [
                (&self.smaller, 0, 0, [1.0 / size[0] as f32, 1.0 / size[1] as f32, 0.0, 0.0]),
                (&self.softer, 1, 1, [texel[0] * unit, 0.0, 0.0, 0.0]),
                (&self.softer, 3, 0, [0.0, texel[1] * unit, 0.0, 0.0]),
                (&self.softer, 1, 1, [texel[0] * unit * 0.6, 0.0, 0.0, 0.0]),
                (&self.softer, 3, 0, [0.0, texel[1] * unit * 0.6, 0.0, 0.0]),
            ];
            for (pipeline, from, to, step) in steps {
                let into = &between.small[to];
                turns(list, into, READ, DRAWN);
                self.device.CreateRenderTargetView(into, None, room(to));
                list.OMSetRenderTargets(1, Some(&room(to)), false, None);
                list.SetPipelineState(pipeline);
                list.SetGraphicsRootDescriptorTable(1, seen(from));
                list.SetGraphicsRoot32BitConstants(2, 4, step.as_ptr().cast(), 0);
                list.DrawInstanced(3, 1, 0, 0);
                turns(list, into, DRAWN, READ);
            }
            list.OMSetRenderTargets(1, Some(&onto.target), false, None);
            list.SetPipelineState(&glass);
            list.SetGraphicsRootDescriptorTable(1, seen(0));
            covers(corner[0] as f32, corner[1] as f32, scene.size[0] as f32, scene.size[1] as f32);
            let seen_part = |i: usize| [corner[i].max(0), (corner[i] + scene.size[i] as i32).min(onto.size[i] as i32)];
            let [[l, r], [t, b]] = [seen_part(0), seen_part(1)];
            list.RSSetScissorRects(&[RECT { left: l, top: t, right: r, bottom: b }]);
            list.DrawInstanced(3, 1, 0, 0);
        }
        Ok(kept)
    }
}
