//! Driver pipeline state & root signature deduplication (`LARP_PSO_SHARE`).
//!
//! From SHADDER v11.5 (GPL-3.0-or-later). WERFESR: opt-in here (`LARP_PSO_SHARE=1`, launcher
//! `pso_share`). With `1`, two kept `HostPipeline` entries that hand the D3D12
//! driver byte-identical descriptions (e.g. mesh pipelines differing only in
//! dropped input layout / strip cut / topology, or graphics pipelines differing
//! only in dropped integer-RT blend state) share one driver `ID3D12PipelineState`
//! and `ID3D12RootSignature`, immediately freeing the duplicate driver object
//! from VRAM and letting `draw::State::bind` skip redundant `SetPipelineState`
//! calls. `=report` only counts, `=verify` also compares the bytes; unset or `0` is off.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::core::IUnknown;

use super::host::HostPipeline;

const REPORT: u8 = 1;
const VERIFY: u8 = 2;
const ON: u8 = 3;

/// 0 off, 1 report, 2 verify, 3 on (`1`); off by default, read once.
fn mode() -> u8 {
    static M: OnceLock<u8> = OnceLock::new();
    *M.get_or_init(|| {
        let v = std::env::var("LARP_PSO_SHARE").unwrap_or_default();
        let m = match v.trim() {
            "" | "0" | "off" | "false" => 0,
            "report" => REPORT,
            "verify" => VERIFY,
            "1" | "on" | "true" => ON,
            other => {
                tracing::warn!(value = other, "LARP_PSO_SHARE: 0, report, verify or 1; left off");
                0
            }
        };
        m
    })
}

/// Any active mode (`report`, `verify`, or `1`).
#[inline]
pub(crate) fn on() -> bool {
    mode() != 0
}

/// `1`: equal contents share one driver object.
#[inline]
pub(crate) fn applied() -> bool {
    mode() == ON
}

/// What a host pipeline hands the driver, as a content hash (`HostPipeline::content`).
pub(crate) struct Content {
    pub(crate) id: u128,
    /// `verify`: the bytes the id is made of, until the pipeline is kept ([`kept`]).
    bytes: Option<Vec<u8>>,
}

/// Hashes every field handed to the driver (no padding bytes).
pub(super) struct W {
    full: blake3::Hasher,
    bytes: Option<Vec<u8>>,
}

impl W {
    fn new(form: &str) -> W {
        let mut w = W {
            full: blake3::Hasher::new(),
            bytes: (mode() == VERIFY).then(Vec::new),
        };
        w.blob(form.as_bytes());
        w
    }

    fn put(&mut self, b: &[u8]) {
        self.full.update(b);
        if let Some(v) = &mut self.bytes {
            v.extend_from_slice(b);
        }
    }

    fn u32(&mut self, v: u32) {
        self.put(&v.to_le_bytes());
    }

    fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }

    fn blob(&mut self, b: &[u8]) {
        self.put(&(b.len() as u64).to_le_bytes());
        self.put(b);
    }

    fn code(&mut self, c: &D3D12_SHADER_BYTECODE) {
        if c.pShaderBytecode.is_null() || c.BytecodeLength == 0 {
            self.blob(&[]);
            return;
        }
        // SAFETY: the creation's own code, alive for the creation call this follows.
        let bytes = unsafe { std::slice::from_raw_parts(c.pShaderBytecode.cast::<u8>(), c.BytecodeLength) };
        self.blob(bytes);
    }

    fn blend(&mut self, b: &D3D12_BLEND_DESC) {
        self.i32(b.AlphaToCoverageEnable.0);
        self.i32(b.IndependentBlendEnable.0);
        for t in &b.RenderTarget {
            self.i32(t.BlendEnable.0);
            self.i32(t.LogicOpEnable.0);
            self.i32(t.SrcBlend.0);
            self.i32(t.DestBlend.0);
            self.i32(t.BlendOp.0);
            self.i32(t.SrcBlendAlpha.0);
            self.i32(t.DestBlendAlpha.0);
            self.i32(t.BlendOpAlpha.0);
            self.i32(t.LogicOp.0);
            self.u32(u32::from(t.RenderTargetWriteMask));
        }
    }

    fn raster(&mut self, r: &D3D12_RASTERIZER_DESC) {
        self.i32(r.FillMode.0);
        self.i32(r.CullMode.0);
        self.i32(r.FrontCounterClockwise.0);
        self.u32(r.DepthBias as u32);
        self.u32(r.DepthBiasClamp.to_bits());
        self.u32(r.SlopeScaledDepthBias.to_bits());
        self.i32(r.DepthClipEnable.0);
        self.i32(r.MultisampleEnable.0);
        self.i32(r.AntialiasedLineEnable.0);
        self.u32(r.ForcedSampleCount);
        self.i32(r.ConservativeRaster.0);
    }

    fn face(&mut self, f: &D3D12_DEPTH_STENCILOP_DESC) {
        self.i32(f.StencilFailOp.0);
        self.i32(f.StencilDepthFailOp.0);
        self.i32(f.StencilPassOp.0);
        self.i32(f.StencilFunc.0);
    }

    fn depth(&mut self, d: &D3D12_DEPTH_STENCIL_DESC, bounds: Option<bool>) {
        self.i32(d.DepthEnable.0);
        self.i32(d.DepthWriteMask.0);
        self.i32(d.DepthFunc.0);
        self.i32(d.StencilEnable.0);
        self.u32(u32::from(d.StencilReadMask));
        self.u32(u32::from(d.StencilWriteMask));
        self.face(&d.FrontFace);
        self.face(&d.BackFace);
        match bounds {
            None => self.u32(0xffff_ffff),
            Some(b) => self.u32(u32::from(b)),
        }
    }

    fn inputs(&mut self, l: &D3D12_INPUT_LAYOUT_DESC) {
        if l.pInputElementDescs.is_null() || l.NumElements == 0 {
            self.u32(0);
            return;
        }
        self.u32(l.NumElements);
        // SAFETY: the creation's own elements and their names, alive for the creation call this follows.
        let elements = unsafe { std::slice::from_raw_parts(l.pInputElementDescs, l.NumElements as usize) };
        for e in elements {
            let name = if e.SemanticName.0.is_null() {
                &[][..]
            } else {
                // SAFETY: as above, a NUL-terminated name.
                unsafe { std::ffi::CStr::from_ptr(e.SemanticName.0.cast()).to_bytes() }
            };
            self.blob(name);
            self.u32(e.SemanticIndex);
            self.i32(e.Format.0);
            self.u32(e.InputSlot);
            self.u32(e.AlignedByteOffset);
            self.i32(e.InputSlotClass.0);
            self.u32(e.InstanceDataStepRate);
        }
    }

    fn targets(&mut self, count: u32, formats: &[DXGI_FORMAT; 8], dsv: DXGI_FORMAT, samples: &DXGI_SAMPLE_DESC) {
        self.u32(count);
        for f in formats {
            self.i32(f.0);
        }
        self.i32(dsv.0);
        self.u32(samples.Count);
        self.u32(samples.Quality);
    }

    pub(super) fn done(self) -> Box<Content> {
        let id = u128::from_le_bytes(self.full.finalize().as_bytes()[..16].try_into().unwrap_or([0; 16]));
        let content = Box::new(Content { id, bytes: self.bytes });
        note_made(id);
        content
    }
}

/// A compute pipeline's content.
pub(super) fn compute(root_blob: &[u8], d: &D3D12_COMPUTE_PIPELINE_STATE_DESC) -> Box<Content> {
    let mut w = W::new("compute desc");
    w.blob(root_blob);
    w.code(&d.CS);
    w.u32(d.NodeMask);
    w.i32(d.Flags.0);
    w.done()
}

/// A graphics pipeline's content (or stream with `DEPTH_STENCIL1` when `depth1` is `Some`).
pub(super) fn graphics(
    root_blob: &[u8],
    d: &D3D12_GRAPHICS_PIPELINE_STATE_DESC,
    depth1: Option<&D3D12_DEPTH_STENCIL_DESC1>,
) -> Box<Content> {
    let mut w = W::new(if depth1.is_some() { "graphics stream ds1" } else { "graphics desc" });
    w.blob(root_blob);
    for c in [&d.VS, &d.PS, &d.DS, &d.HS, &d.GS] {
        w.code(c);
    }
    let so = &d.StreamOutput;
    w.u32(so.NumEntries);
    w.u32(so.NumStrides);
    w.u32(so.RasterizedStream);
    if !so.pSODeclaration.is_null() || !so.pBufferStrides.is_null() {
        w.put(&(so.pSODeclaration as usize as u64).to_le_bytes());
        w.put(&(so.pBufferStrides as usize as u64).to_le_bytes());
    }
    w.blend(&d.BlendState);
    w.u32(d.SampleMask);
    w.raster(&d.RasterizerState);
    match depth1 {
        Some(d1) => w.depth(
            &D3D12_DEPTH_STENCIL_DESC {
                DepthEnable: d1.DepthEnable,
                DepthWriteMask: d1.DepthWriteMask,
                DepthFunc: d1.DepthFunc,
                StencilEnable: d1.StencilEnable,
                StencilReadMask: d1.StencilReadMask,
                StencilWriteMask: d1.StencilWriteMask,
                FrontFace: d1.FrontFace,
                BackFace: d1.BackFace,
            },
            Some(d1.DepthBoundsTestEnable.as_bool()),
        ),
        None => w.depth(&d.DepthStencilState, None),
    }
    w.inputs(&d.InputLayout);
    w.i32(d.IBStripCutValue.0);
    w.i32(d.PrimitiveTopologyType.0);
    w.targets(d.NumRenderTargets, &d.RTVFormats, d.DSVFormat, &d.SampleDesc);
    w.u32(d.NodeMask);
    w.i32(d.Flags.0);
    w.done()
}

/// A mesh pipeline's content.
#[allow(clippy::too_many_arguments)]
pub(super) fn mesh(
    root_blob: &[u8],
    ms: &D3D12_SHADER_BYTECODE,
    ps: &D3D12_SHADER_BYTECODE,
    blend: &D3D12_BLEND_DESC,
    sample_mask: u32,
    raster: &D3D12_RASTERIZER_DESC,
    depth: &D3D12_DEPTH_STENCIL_DESC,
    depth1: Option<bool>,
    targets: &D3D12_RT_FORMAT_ARRAY,
    dsv: DXGI_FORMAT,
    samples: &DXGI_SAMPLE_DESC,
) -> Box<Content> {
    let mut w = W::new(if depth1.is_some() { "mesh stream ds1" } else { "mesh stream ds" });
    w.blob(root_blob);
    w.code(ms);
    w.code(ps);
    w.blend(blend);
    w.u32(sample_mask);
    w.raster(raster);
    w.depth(depth, depth1);
    w.targets(targets.NumRenderTargets, &targets.RTFormats, dsv, samples);
    w.i32(D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE.0);
    w.done()
}

static MADE: AtomicU64 = AtomicU64::new(0);
static MADE_CONTENTS: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);
static KEPT_CONTENTS: AtomicU64 = AtomicU64::new(0);
static WOULD_SHARE: AtomicU64 = AtomicU64::new(0);
static SHARED: AtomicU64 = AtomicU64::new(0);
static COLLIDES: AtomicU64 = AtomicU64::new(0);

static MADE_IDS: Mutex<Option<HashSet<u128>>> = Mutex::new(None);

fn note_made(id: u128) {
    MADE.fetch_add(1, Relaxed);
    if MADE_IDS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(id) {
        MADE_CONTENTS.fetch_add(1, Relaxed);
    }
}

struct Entry {
    pso: ID3D12PipelineState,
    root: ID3D12RootSignature,
    pso_unk: Option<IUnknown>,
    root_unk: Option<IUnknown>,
    compute: bool,
    mesh: bool,
    bytes: Option<Vec<u8>>,
}

// SAFETY: D3D12 COM objects are free-threaded.
unsafe impl Send for Entry {}

static KEPT_BY_CONTENT: Mutex<Option<HashMap<u128, Entry>>> = Mutex::new(None);

/// Deduplicates a kept host pipeline against any earlier kept one with the exact
/// same driver content id, updating `pso`, `root`, `pso_unk`, and `root_unk`.
pub(super) fn kept(made: &mut HostPipeline) {
    let Some(content) = made.content.as_mut() else {
        return;
    };
    let bytes = content.bytes.take();
    let id = content.id;
    KEPT.fetch_add(1, Relaxed);
    let mut map = KEPT_BY_CONTENT.lock().unwrap_or_else(|e| e.into_inner());
    let map = map.get_or_insert_with(HashMap::new);
    if !map.contains_key(&id) {
        KEPT_CONTENTS.fetch_add(1, Relaxed);
        map.insert(
            id,
            Entry {
                pso: made.pso.clone(),
                root: made.root.clone(),
                pso_unk: made.pso_unk.clone(),
                root_unk: made.root_unk.clone(),
                compute: made.compute,
                mesh: made.mesh,
                bytes,
            },
        );
        return;
    }
    let first = &map[&id];
    WOULD_SHARE.fetch_add(1, Relaxed);
    let mut differ = first.compute != made.compute || first.mesh != made.mesh;
    if let (Some(a), Some(b)) = (&first.bytes, &bytes) {
        differ |= a != b;
    }
    if differ {
        if COLLIDES.fetch_add(1, Relaxed) < 4 {
            tracing::warn!(name = %made.name, "pso share: two kept host pipelines with one content id differ");
        }
        return;
    }
    if applied() {
        made.pso = first.pso.clone();
        made.root = first.root.clone();
        made.pso_unk = first.pso_unk.clone();
        made.root_unk = first.root_unk.clone();
        SHARED.fetch_add(1, Relaxed);
    }
}

pub(super) fn log_summary() {
    let kept = KEPT.load(Relaxed);
    if kept == 0 {
        return;
    }
    tracing::info!(
        made = MADE.load(Relaxed),
        made_unique = MADE_CONTENTS.load(Relaxed),
        kept,
        kept_unique = KEPT_CONTENTS.load(Relaxed),
        deduped = SHARED.load(Relaxed),
        collides = COLLIDES.load(Relaxed),
        "pso share: driver pipeline deduplication summary"
    );
}
