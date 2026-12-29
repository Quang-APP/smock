//! The programs that run on the graphics card. Each is made when it is first needed, so the app starts fast.
use crate::gpu::{Gpu, MASK, PipeOpts, RGBA};
use std::sync::{Arc, OnceLock};
use wgpu::{BlendComponent, BlendFactor as F, BlendOperation as O, BlendState, RenderPipeline, VertexFormat as V, VertexStepMode as S};

pub const COMMON: &str = include_str!("../shaders/common.wgsl");
pub const PATTERNS: &str = include_str!("../shaders/patterns.wgsl");

macro_rules! lazy {
    ($($name:ident),* $(,)?) => {
        #[derive(Default)]
        pub struct Slots { $($name: OnceLock<RenderPipeline>),* }
        impl Pipes {
            /// Makes them all ahead of time, beside the app's own work, so that no first stroke has to wait.
            pub fn warm(self: &Arc<Self>) {
                let me = self.clone();
                let _ = std::thread::Builder::new().name("pipelines".into()).spawn(move || { $(me.$name();)* });
            }
            $(pub fn $name(&self) -> &RenderPipeline { self.slots.$name.get_or_init(|| self.make(stringify!($name))) })* }
    };
}
lazy!(comp_color, mip, dab_max, commit, model_max, dab_add, model_add, stamp, decal, comp_all, mip_mask, smear_in, smear, smear_out, normal);

pub struct Pipes { gpu: Arc<Gpu>, slots: Slots, layer_color: OnceLock<RenderPipeline>, layer_all: OnceLock<RenderPipeline> }

/// The larger of old and new: one even stroke however often the marks overlap.
const MAX: BlendState = BlendState { color: BlendComponent { src_factor: F::One, dst_factor: F::One, operation: O::Max }, alpha: BlendComponent { src_factor: F::One, dst_factor: F::One, operation: O::Max } };
/// Marks lie on top of each other and add up.
const ADD: BlendState = BlendState { color: BlendComponent { src_factor: F::One, dst_factor: F::OneMinusSrc, operation: O::Add }, alpha: BlendComponent { src_factor: F::One, dst_factor: F::OneMinusSrcAlpha, operation: O::Add } };

/// One tile to draw: its cell on the work sheet, its place in the picture, its old pixels.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Cell { pub cell: u32, pub at: [u32; 2], pub code: [u32; 2] }

impl Pipes {
    pub fn new(gpu: &Arc<Gpu>) -> Self { Self { gpu: gpu.clone(), slots: Slots::default(), layer_color: OnceLock::new(), layer_all: OnceLock::new() } }

    // Compiled on first use only: documents without masks/groups retain
    // their original shader, pipeline layout and startup cost.
    pub fn comp_layer_color(&self) -> &RenderPipeline { self.layer_color.get_or_init(|| self.make("comp_layer_color")) }
    pub fn comp_layer_all(&self) -> &RenderPipeline { self.layer_all.get_or_init(|| self.make("comp_layer_all")) }
    fn make(&self, name: &str) -> RenderPipeline {
        let g = &self.gpu;
        let quad = PipeOpts { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() };
        let tri = PipeOpts::default();
        let a_dab = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2];
        let a_model = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2];
        let a_cell = wgpu::vertex_attr_array![0 => Uint32, 1 => Uint32x2, 2 => Uint32x2];
        let a_at = [wgpu::VertexAttribute { format: V::Uint32x2, offset: 4, shader_location: 0 }];
        let a_decal = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3];
        fn buf(stride: usize, step: S, attributes: &[wgpu::VertexAttribute]) -> [Option<wgpu::VertexBufferLayout<'_>>; 1] { [Some(wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode: step, attributes })] }
        let cell = buf(20, S::Instance, &a_cell);
        let at = buf(20, S::Instance, &a_at);
        let dab = |vs, blend, b: &[Option<wgpu::VertexBufferLayout<'_>>], o| g.pipeline(&g.shader("dab", &[include_str!("../shaders/dab.wgsl")]), vs, "fs", b, &[(MASK, Some(blend))], o);
        let comp = || g.shader("comp", &[COMMON, PATTERNS, include_str!("../shaders/comp.wgsl")]);
        let comp_layers = || g.shader("comp_layers", &[COMMON, PATTERNS, include_str!("../shaders/comp_layers.wgsl")]);
        let blit = || g.shader("blit", &[include_str!("../shaders/blit.wgsl")]);
        match name {
            "dab_max" => dab("flat_vs", MAX, &buf(24, S::Instance, &a_dab), quad),
            "dab_add" => dab("flat_vs", ADD, &buf(24, S::Instance, &a_dab), quad),
            "model_max" => dab("model_vs", MAX, &buf(44, S::Vertex, &a_model), tri),
            "model_add" => dab("model_vs", ADD, &buf(44, S::Vertex, &a_model), tri),
            "commit" => g.pipeline(&g.shader("commit", &[COMMON, include_str!("../shaders/commit.wgsl")]), "vs", "fs", &cell, &[(RGBA, None)], quad),
            "stamp" => g.pipeline(&g.shader("stamp", &[COMMON, include_str!("../shaders/stamp.wgsl")]), "vs", "fs", &cell, &[(RGBA, None)], quad),
            "decal" => g.pipeline(&g.shader("decal", &[include_str!("../shaders/decal.wgsl")]), "vs", "fs", &buf(20, S::Vertex, &a_decal), &[(RGBA, None)], PipeOpts { depth: Some((true, wgpu::CompareFunction::LessEqual)), ..Default::default() }),
            "comp_color" => g.pipeline(&comp(), "vs", "fs_color", &at, &[(RGBA, None)], quad),
            "comp_all" => g.pipeline(&comp(), "vs", "fs_all", &at, &[(RGBA, None), (RGBA, None), (MASK, None)], quad),
            "comp_layer_color" => g.pipeline(&comp_layers(), "vs", "fs_color", &at, &[(RGBA, None)], quad),
            "comp_layer_all" => g.pipeline(&comp_layers(), "vs", "fs_all", &at, &[(RGBA, None), (RGBA, None), (MASK, None)], quad),
            "mip" => g.pipeline(&blit(), "vs", "fs", &[], &[(RGBA, None)], tri),
            "mip_mask" => g.pipeline(&blit(), "vs", "fs", &[], &[(MASK, None)], tri),
            "normal" => g.pipeline(&g.shader("normal", &[include_str!("../shaders/normal.wgsl")]), "vs", "fs", &[], &[(RGBA, None)], tri),
            "smear" => g.pipeline(&g.shader("smear", &[COMMON, include_str!("../shaders/smear.wgsl")]), "vs", "fs", &[], &[(wgpu::TextureFormat::Rgba16Float, None)], quad),
            "smear_in" => g.pipeline(&g.shader("smear_in", &[COMMON, include_str!("../shaders/smear_in.wgsl")]), "vs", "fs", &cell, &[(wgpu::TextureFormat::Rgba16Float, None)], quad),
            "smear_out" => g.pipeline(&g.shader("smear_out", &[include_str!("../shaders/smear_out.wgsl")]), "vs", "fs", &cell, &[(RGBA, None)], quad),
            _ => unreachable!("{name}"),
        }
    }
}
