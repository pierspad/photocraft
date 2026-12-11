//! Native worker entrypoint. No editor document or network access occurs here.
use crate::{
    MlError, Model,
    runtime::{Inference, SIDE, write_reply},
};
use ort::{
    environment::Environment,
    session::{Session, builder::GraphOptimizationLevel},
    value::Tensor,
};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    time::Instant,
};
struct Cached {
    session: Session,
    _env: Environment,
    cpu: bool,
    provider: String,
    fallback: Option<String>,
}
pub fn worker_main() -> Result<(), MlError> {
    let root = std::env::var_os("PHOTOCRAFT_SUBJECT_WORKER_ROOT")
        .map(PathBuf::from)
        .ok_or_else(|| MlError::Backend("subject worker has no model directory".into()))?;
    let id = std::env::var("PHOTOCRAFT_SUBJECT_WORKER_MODEL").unwrap_or("lite".into());
    let model = Model::from_id(&id).ok_or_else(|| MlError::BadInput("unknown subject model".into()))?;
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    let mut cached = None;
    loop {
        let mut cpu = [0];
        match input.read_exact(&mut cpu) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(MlError::Backend(e.to_string())),
        }
        let mut bytes = vec![0; 3 * SIDE * SIDE * 4];
        input.read_exact(&mut bytes).map_err(|e| MlError::Backend(e.to_string()))?;
        let values = bytes.as_chunks::<4>().0.iter().map(|p| f32::from_le_bytes(*p)).collect::<Vec<_>>();
        let result = infer(&root, model, values, cpu[0] != 0, &mut cached);
        write_reply(&mut output, result)?;
    }
}
fn infer(root: &Path, model: Model, values: Vec<f32>, cpu: bool, cached: &mut Option<Cached>) -> Result<Inference, MlError> {
    let start = Instant::now();
    let load_seconds = if cached.as_ref().is_none_or(|c| c.cpu != cpu) {
        *cached = Some(load(root, model, cpu)?);
        start.elapsed().as_secs_f64()
    } else {
        0.0
    };
    let input = Tensor::from_array(([1usize, 3, SIDE, SIDE], values)).map_err(backend)?;
    let forward = Instant::now();
    let mut extra_load = 0.0;
    let c = cached.as_mut().ok_or_else(|| MlError::Backend("model session was not created".into()))?;
    let logits = match run(c, &input) {
        Ok(logits) => logits,
        Err(error) if c.provider == "WebGPU" => {
            let start = Instant::now();
            // Release GPU allocations before constructing the CPU session.
            *cached = None;
            let mut replacement = load(root, model, true)?;
            replacement.cpu = cpu;
            replacement.fallback = Some(format!("GPU inference failed; using CPU: {error}"));
            extra_load = start.elapsed().as_secs_f64();
            let logits = run(&mut replacement, &input)?;
            *cached = Some(replacement);
            logits
        }
        Err(error) => return Err(error),
    };
    let c = cached.as_ref().ok_or_else(|| MlError::Backend("model session was not created".into()))?;
    Ok(Inference {
        provider: c.provider.clone(),
        fallback: c.fallback.clone(),
        load_seconds: load_seconds + extra_load,
        forward_seconds: forward.elapsed().as_secs_f64() - extra_load,
        logits,
    })
}
fn run(c: &mut Cached, input: &Tensor<f32>) -> Result<Vec<f32>, MlError> {
    let outputs = c.session.run(ort::inputs![input.view()]).map_err(backend)?;
    let (shape, values) = outputs[0].try_extract_tensor::<f32>().map_err(backend)?;
    if shape.as_ref() != [1, 1, SIDE as i64, SIDE as i64] || values.iter().any(|v| !v.is_finite()) {
        return Err(MlError::Backend("invalid subject model output".into()));
    }
    Ok(values.to_vec())
}

fn load(root: &Path, model: Model, cpu: bool) -> Result<Cached, MlError> {
    let mut stamp = Instant::now();
    let model_path = root.join(model.file_name());
    let mut file = File::open(&model_path).map_err(|e| MlError::Backend(e.to_string()))?;
    crate::install::verify(&mut file, model.size_bytes(), model.sha256())?;
    trace("verify-weights", &mut stamp);
    let (core, plugin_path) = crate::bundle::runtime_paths(root)?;
    trace("verify-runtime", &mut stamp);
    let env = ort::init_from(core).map_err(backend)?.with_telemetry(false).build().map_err(backend)?;
    trace("environment", &mut stamp);
    let mut fallback = None;
    if !cpu {
        if let Some(path) = plugin_path {
            match env.register_ep_library("photocraft-webgpu", path) {
                Ok(()) => {
                    trace("register-plugin", &mut stamp);
                    let devices = env
                        .devices()
                        .filter(|d| d.ep().unwrap_or("") == "WebGpuExecutionProvider" && d.hardware_device().ty() == ort::memory::DeviceType::GPU)
                        .take(1)
                        .collect::<Vec<_>>();
                    trace("enumerate-devices", &mut stamp);
                    if !devices.is_empty() {
                        let options = vec![("preferredLayout".to_owned(), "NHWC".to_owned()), ("powerPreference".to_owned(), "high-performance".to_owned())];
                        let session = Session::builder(&env)
                            .map_err(backend)?
                            // GPU kernels do the expensive work; avoid a spinning CPU pool.
                            .with_intra_threads(1)
                            .map_err(backend)?
                            .with_inter_threads(1)
                            .map_err(backend)?
                            // GPU partitioning does not need CPU-only layout/fusion passes.
                            .with_optimization_level(GraphOptimizationLevel::Level1)
                            .map_err(backend)?
                            .with_devices(devices, Some(&options))
                            .map_err(backend)
                            .and_then(|mut b| b.commit_from_file(&model_path).map_err(backend));
                        trace("create-gpu-session", &mut stamp);
                        match session {
                            Ok(session) => return Ok(Cached { session, _env: env, cpu, provider: "WebGPU".into(), fallback: None }),
                            Err(e) => fallback = Some(e.to_string()),
                        }
                    } else {
                        fallback = Some("no compatible GPU was found".into());
                    }
                }
                Err(e) => fallback = Some(e.to_string()),
            }
        } else {
            fallback = Some("GPU components are unavailable; using CPU".into());
        }
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let session = Session::builder(&env)
        .map_err(backend)?
        .with_intra_threads(threads)
        .map_err(backend)?
        .with_inter_threads(1)
        .map_err(backend)?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(backend)?
        .commit_from_file(model_path)
        .map_err(backend)?;
    Ok(Cached { session, _env: env, cpu, provider: "CPU".into(), fallback })
}
fn backend(e: impl std::fmt::Display) -> MlError {
    MlError::Backend(e.to_string())
}

fn trace(label: &str, stamp: &mut Instant) {
    if std::env::var_os("PHOTOCRAFT_MODEL_TRACE").is_some() {
        eprintln!("subject-load {label} {:.6}", stamp.elapsed().as_secs_f64());
    }
    *stamp = Instant::now();
}
