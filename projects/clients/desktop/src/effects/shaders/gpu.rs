//! An offscreen, bounded compute pass. Only the pixel buffer and 3 vec4s are bound.
use anyhow::{Context, Result, ensure};
use std::time::Duration;
use wgpu::*;

const WG_HEADER: &str = r#"
@group(0) @binding(0) var<uniform> data: array<vec4f,3>;
@group(0) @binding(1) var<storage,read_write> pixels: array<u32>;
"#;
const WG_MAIN: &str = r#"
@compute @workgroup_size(8,8)
fn render(@builtin(global_invocation_id) id:vec3u){
    let size=vec2u(data[0].xy);
    if(id.x>=size.x || id.y>=size.y){return;}
    let c=mainImage((vec2f(id.xy)+0.5)/data[0].xy,data[0].z);
    pixels[id.x+id.y*size.x]=pack4x8unorm(c.bgra);
}
"#;
const GL_HEADER: &str = r#"#version 450
layout(local_size_x=8,local_size_y=8) in;
layout(set=0,binding=0) uniform Params {vec4 data[3];};
layout(set=0,binding=1) buffer Output {uint pixels[];};
#define iTime data[0].z
#define iResolution vec3(data[0].xy,1.)
#define iMouse vec4(data[1].xy*data[0].xy,0.,0.)
"#;
const GL_MAIN: &str = r#"
void main(){
    uvec2 id=gl_GlobalInvocationID.xy;
    uvec2 size=uvec2(data[0].xy);
    if(any(greaterThanEqual(id,size)))return;
    vec4 c=vec4(0.);
    mainImage(c,vec2(id.x,size.y-1u-id.y)+0.5);
    pixels[id.x+id.y*size.x]=packUnorm4x8(c.bgra);
}
"#;
fn prepare(code: &str) -> Result<String> {
    ensure!(
        !code.trim().is_empty() && code.len() <= 16384,
        "Enter up to 16 KiB of shader code"
    );
    let glsl = code.contains("void mainImage");
    ensure!(
        !code.contains('#') && !code.contains('@') && !code.contains('\\'),
        "Directives and extra bindings are unavailable"
    );
    for token in code.split(|c: char| !c.is_alphanumeric() && c != '_') {
        ensure!(
            !matches!(
                token,
                "loop"
                    | "for"
                    | "while"
                    | "do"
                    | "pixels"
                    | "layout"
                    | "var_import"
                    | "workgroupBarrier"
                    | "storageBarrier"
            ),
            "Unsupported shader token {token}"
        );
    }
    let source = if glsl {
        format!("{GL_HEADER}\n{code}\n{GL_MAIN}")
    } else {
        format!("{WG_HEADER}\n{code}\n{WG_MAIN}")
    };
    let module = if glsl {
        naga::front::glsl::Frontend::default()
            .parse(
                &naga::front::glsl::Options::from(naga::ShaderStage::Compute),
                &source,
            )
            .map_err(|e| anyhow::anyhow!("{}", e.emit_to_string(&source)))?
    } else {
        naga::front::wgsl::parse_str(&source)
            .map_err(|e| anyhow::anyhow!("{}", e.emit_to_string(&source)))?
    };
    ensure!(
        module.entry_points.len() == 1 && module.functions.len() <= 24,
        "One entry point and up to 24 functions allowed"
    );
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|e| anyhow::anyhow!("{}", e.emit_to_string(&source)))?;
    if glsl {
        Ok(naga::back::wgsl::write_string(
            &module,
            &info,
            naga::back::wgsl::WriterFlags::empty(),
        )?)
    } else {
        Ok(source)
    }
}

pub struct Engine {
    device: Device,
    queue: Queue,
    params: Buffer,
    output: Buffer,
    staging: Buffer,
    active: Option<(String, ComputePipeline, BindGroup)>,
}
const MAX: u64 = 640 * 360 * 4;
impl Engine {
    pub fn new() -> Result<Self> {
        let instance = Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::LowPower,
            ..Default::default()
        }))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))?;
        let buf = |size, usage| {
            device.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Ok(Self {
            params: buf(48, BufferUsages::UNIFORM | BufferUsages::COPY_DST),
            output: buf(MAX, BufferUsages::STORAGE | BufferUsages::COPY_SRC),
            staging: buf(MAX, BufferUsages::MAP_READ | BufferUsages::COPY_DST),
            device,
            queue,
            active: None,
        })
    }
    fn compile(&mut self, code: &str) -> Result<()> {
        let wgsl = prepare(code)?;
        let scope = self.device.push_error_scope(ErrorFilter::Validation);
        let module = self.device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(wgsl.into()),
        });
        let pipeline = self
            .device
            .create_compute_pipeline(&ComputePipelineDescriptor {
                label: None,
                layout: None,
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                cache: None,
            });
        if let Some(error) = pollster::block_on(scope.pop()) {
            anyhow::bail!("{error}");
        }
        let bind = self.device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.params.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: self.output.as_entire_binding(),
                },
            ],
        });
        self.active = Some((code.into(), pipeline, bind));
        Ok(())
    }
    pub fn frame(&mut self, code: &str, values: [f32; 12]) -> Result<image::RgbaImage> {
        if self.active.as_ref().is_none_or(|a| a.0 != code) {
            self.compile(code)?;
        }
        let (_, pipeline, bind) = self.active.as_ref().context("missing pipeline")?;
        let (w, h) = (values[0] as u32, values[1] as u32);
        let bytes = u64::from(w) * u64::from(h) * 4;
        ensure!(bytes <= MAX, "Frame too large");
        self.queue.write_buffer(
            &self.params,
            0,
            &values
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect::<Vec<_>>(),
        );
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        encoder.copy_buffer_to_buffer(&self.output, 0, &self.staging, 0, bytes);
        let index = self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        self.staging.map_async(MapMode::Read, ..bytes, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(PollType::Wait {
            submission_index: Some(index),
            timeout: Some(Duration::from_secs(2)),
        })?;
        rx.recv_timeout(Duration::from_secs(1))??;
        let raw = self.staging.get_mapped_range(..bytes)?.to_vec();
        self.staging.unmap();
        image::RgbaImage::from_raw(w, h, raw).context("invalid frame")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn templates_compile() {
        for code in [
            super::super::AURORA,
            super::super::ORBIT,
            super::super::GLSL,
        ] {
            let source = super::prepare(code).unwrap();
            naga::front::wgsl::parse_str(&source).unwrap();
        }
        for code in [
            "",
            "fn bad(",
            "loop {}",
            "@group(0)",
            "void mainImage(){while(true){}}",
        ] {
            assert!(super::prepare(code).is_err());
        }
    }
    #[test]
    #[ignore = "requires a GPU adapter"]
    fn renders() {
        let mut engine = super::Engine::new().unwrap();
        for code in [
            super::super::AURORA,
            super::super::ORBIT,
            super::super::GLSL,
        ] {
            let image = engine
                .frame(code, [320., 96., 1., 1., 0., 0., 0., 0., 1., 0., 0., 0.])
                .unwrap();
            assert!(image.pixels().any(|p| p.0[3] > 0));
        }
    }
}
