//! The programs that run on the graphics card. Each is made when it is first needed, so the app starts fast.
use crate::gpu::{Gpu, MASK, PipeOpts, RGBA, TONED};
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
lazy!(comp_color, mip, dab_max, commit, model_max, dab_add, model_add, stamp, decal, comp_all, mip_mask, smear_in, smear, smear_out, normal, dab_over, model_over);

pub struct Pipes { gpu: Arc<Gpu>, slots: Slots, layer_color: OnceLock<RenderPipeline>, layer_all: OnceLock<RenderPipeline>, adjust_color: OnceLock<RenderPipeline>, adjust_all: OnceLock<RenderPipeline>, adjust_warm_color: OnceLock<()>, adjust_warm_all: OnceLock<()>, gradient: OnceLock<RenderPipeline> }

/// The larger of old and new: one even stroke however often the marks overlap.
const MAX: BlendState = BlendState { color: BlendComponent { src_factor: F::One, dst_factor: F::One, operation: O::Max }, alpha: BlendComponent { src_factor: F::One, dst_factor: F::One, operation: O::Max } };
/// Marks lie on top of each other and add up.
const ADD: BlendState = BlendState { color: BlendComponent { src_factor: F::One, dst_factor: F::OneMinusSrc, operation: O::Add }, alpha: BlendComponent { src_factor: F::One, dst_factor: F::OneMinusSrcAlpha, operation: O::Add } };

/// A mark hides what lies below it; its tone comes multiplied by its coverage.
const OVER: BlendState = BlendState { color: BlendComponent { src_factor: F::One, dst_factor: F::OneMinusSrcAlpha, operation: O::Add }, alpha: BlendComponent { src_factor: F::One, dst_factor: F::OneMinusSrcAlpha, operation: O::Add } };

/// One tile to draw: its cell on the work sheet, its place in the picture, its old pixels.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Cell { pub cell: u32, pub at: [u32; 2], pub code: [u32; 2] }

impl Pipes {
    pub fn new(gpu: &Arc<Gpu>) -> Self { Self { gpu: gpu.clone(), slots: Slots::default(), layer_color: OnceLock::new(), layer_all: OnceLock::new(), adjust_color: OnceLock::new(), adjust_all: OnceLock::new(), adjust_warm_color: OnceLock::new(), adjust_warm_all: OnceLock::new(), gradient: OnceLock::new() } }

    // Compiled on first use only: documents without masks/groups retain
    // their original shader, pipeline layout and startup cost.
    pub fn comp_layer_color(&self) -> &RenderPipeline { self.layer_color.get_or_init(|| self.make("comp_layer_color")) }
    pub fn comp_layer_all(&self) -> &RenderPipeline { self.layer_all.get_or_init(|| self.make("comp_layer_all")) }
    pub fn gradient(&self) -> &RenderPipeline { self.gradient.get_or_init(|| self.make("gradient")) }
    pub fn comp_adjust_color(&self) -> &RenderPipeline { self.adjust_color.get_or_init(|| self.make("comp_adjust_color")) }
    pub fn comp_adjust_all(&self) -> &RenderPipeline { self.adjust_all.get_or_init(|| self.make("comp_adjust_all")) }
    /// Only called after the user creates an adjustment row. A neutral row
    /// can render with the existing compositor immediately while the shader
    /// compiles alongside the UI. At most one worker per output variant.
    pub fn prepare_adjust(self: &Arc<Self>, full: bool) {
        let (ready,once)=if full { (&self.adjust_all,&self.adjust_warm_all) } else { (&self.adjust_color,&self.adjust_warm_color) };
        if ready.get().is_some() {return;}
        once.get_or_init(|| {
            let me=self.clone();
            let _=std::thread::Builder::new().name("adjustment shader".into()).spawn(move|| {
                if full {me.comp_adjust_all();} else {me.comp_adjust_color();}
            });
        });
    }
    fn make(&self, name: &str) -> RenderPipeline {
        let g = &self.gpu;
        let quad = PipeOpts { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() };
        let tri = PipeOpts::default();
        let a_dab = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2];
        let a_model = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2];
        let a_stamp = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 4 => Float32x3];
        let a_solid = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 4 => Float32x3];
        let a_cell = wgpu::vertex_attr_array![0 => Uint32, 1 => Uint32x2, 2 => Uint32x2];
        let a_at = [wgpu::VertexAttribute { format: V::Uint32x2, offset: 4, shader_location: 0 }];
        let a_decal = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x3];
        fn buf(stride: usize, step: S, attributes: &[wgpu::VertexAttribute]) -> [Option<wgpu::VertexBufferLayout<'_>>; 1] { [Some(wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode: step, attributes })] }
        let cell = buf(20, S::Instance, &a_cell);
        let at = buf(20, S::Instance, &a_at);
        let dab = |vs, blend, b: &[Option<wgpu::VertexBufferLayout<'_>>], o| g.pipeline(&g.shader("dab", &[include_str!("../shaders/dab.wgsl")]), vs, "fs", b, &[(MASK, Some(blend))], o);
        let stamp = |vs, b: &[Option<wgpu::VertexBufferLayout<'_>>], o| g.pipeline(&g.shader("stamps", &[include_str!("../shaders/stamps.wgsl")]), vs, "fs", b, &[(TONED, Some(OVER))], o);
        let comp = || g.shader("comp", &[COMMON, PATTERNS, include_str!("../shaders/comp.wgsl")]);
        let comp_layers = || g.shader("comp_layers", &[COMMON, PATTERNS, include_str!("../shaders/comp_layers.wgsl")]);
        let comp_adjust = || g.shader("comp_adjust", &[COMMON, PATTERNS, include_str!("../shaders/comp_adjust.wgsl")]);
        let blit = || g.shader("blit", &[include_str!("../shaders/blit.wgsl")]);
        match name {
            "dab_max" => dab("flat_vs", MAX, &buf(36, S::Instance, &a_dab), quad),
            "dab_add" => dab("flat_vs", ADD, &buf(36, S::Instance, &a_dab), quad),
            "model_max" => dab("model_vs", MAX, &buf(56, S::Vertex, &a_model), tri),
            "model_add" => dab("model_vs", ADD, &buf(56, S::Vertex, &a_model), tri),
            "dab_over" => stamp("flat_vs", &buf(36, S::Instance, &a_stamp), quad),
            "model_over" => stamp("model_vs", &buf(56, S::Vertex, &a_solid), tri),
            "commit" => g.pipeline(&g.shader("commit", &[COMMON, include_str!("../shaders/commit.wgsl")]), "vs", "fs", &cell, &[(RGBA, None)], quad),
            "gradient" => g.pipeline(&g.shader("gradient", &[COMMON, include_str!("../shaders/gradient.wgsl")]), "vs", "fs", &cell, &[(RGBA, None)], quad),
            "stamp" => g.pipeline(&g.shader("stamp", &[COMMON, include_str!("../shaders/stamp.wgsl")]), "vs", "fs", &cell, &[(RGBA, None)], quad),
            "decal" => g.pipeline(&g.shader("decal", &[include_str!("../shaders/decal.wgsl")]), "vs", "fs", &buf(20, S::Vertex, &a_decal), &[(RGBA, None)], PipeOpts { depth: Some((true, wgpu::CompareFunction::LessEqual)), ..Default::default() }),
            "comp_color" => g.pipeline(&comp(), "vs", "fs_color", &at, &[(RGBA, None)], quad),
            "comp_all" => g.pipeline(&comp(), "vs", "fs_all", &at, &[(RGBA, None), (RGBA, None), (MASK, None)], quad),
            "comp_layer_color" => g.pipeline(&comp_layers(), "vs", "fs_color", &at, &[(RGBA, None)], quad),
            "comp_layer_all" => g.pipeline(&comp_layers(), "vs", "fs_all", &at, &[(RGBA, None), (RGBA, None), (MASK, None)], quad),
            "comp_adjust_color" => g.pipeline(&comp_adjust(), "vs", "fs_color", &at, &[(RGBA, None)], quad),
            "comp_adjust_all" => g.pipeline(&comp_adjust(), "vs", "fs_all", &at, &[(RGBA, None), (RGBA, None), (MASK, None)], quad),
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
