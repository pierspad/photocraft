//! Optional local subject model lifecycle and shared image-to-selection pipeline.
use crate::{EngineError, Result, Session, commands::CommandSpec, jobs::JobCtx};
#[cfg(not(target_arch = "wasm32"))]
use photocraft_algo::segment::{Region, Sampler};
#[cfg(not(target_arch = "wasm32"))]
use photocraft_doc::Document;
use serde_json::{Value, json};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub struct ModelState {
    runtime: Option<Arc<photocraft_ml::Runtime>>,
}
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
pub struct ModelState;

pub(crate) fn validate(p: &Value, cmd: &str) -> Result<()> {
    for (name, choices) in [("engine", &["auto", "model", "classical"][..]), ("device", &["auto", "cpu"][..])] {
        if let Some(value) = p.get(name)
            && !value.as_str().is_some_and(|s| choices.contains(&s))
        {
            return Err(EngineError::BadParams { cmd: cmd.into(), msg: format!("{name} must be {}", choices.join(", ")) });
        }
    }
    #[cfg(target_arch = "wasm32")]
    if p.get("engine").and_then(Value::as_str) == Some("model") {
        return Err(EngineError::Other("local subject models are unavailable in the browser".into()));
    }
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
fn map(error: photocraft_ml::MlError) -> EngineError {
    match error {
        photocraft_ml::MlError::Cancelled => EngineError::Cancelled,
        e => EngineError::Other(e.to_string()),
    }
}
pub fn configure(s: &mut Session, p: &Value) -> Result<Value> {
    #[cfg(target_arch = "wasm32")]
    let _ = p;
    #[cfg(not(target_arch = "wasm32"))]
    {
        if p.get("model").is_some() {
            switch_runtime(s, requested_model(p)?)?;
        }
        if s.slot_or_default::<ModelState>().runtime.is_none() {
            s.slot_or_default_mut::<ModelState>().runtime = Some(Arc::new(photocraft_ml::Runtime::new().map_err(map)?));
        }
    }
    status(s, &json!({}))
}
fn status(s: &mut Session, _: &Value) -> Result<Value> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let model = current_model(s);
        let mut value = serde_json::to_value(photocraft_ml::bundle_status_for(model)).map_err(|e| EngineError::Other(e.to_string()))?;
        value["model"] = json!(model.id());
        value["models"] = json!(
            photocraft_ml::Model::ALL
                .iter()
                .map(|m| json!({"id":m.id(),"bytes":m.size_bytes(),"installed":photocraft_ml::bundle_status_for(*m).installed}))
                .collect::<Vec<_>>()
        );
        value["configured"] = json!(s.slot_or_default::<ModelState>().runtime.is_some());
        value["loaded"] = json!(s.slot_or_default::<ModelState>().runtime.as_ref().is_some_and(|r| r.loaded()));
        Ok(value)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = s;
        Ok(json!({"supported":false,"installed":false,"loaded":false,"download_bytes":0}))
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn current_model(s: &Session) -> photocraft_ml::Model {
    s.slot_or_default::<ModelState>().runtime.as_ref().map_or_else(photocraft_ml::selected_model, |r| r.model())
}
#[cfg(not(target_arch = "wasm32"))]
fn requested_model(p: &Value) -> Result<photocraft_ml::Model> {
    p.get("model")
        .and_then(Value::as_str)
        .and_then(photocraft_ml::Model::from_id)
        .ok_or_else(|| EngineError::BadParams { cmd: "models.subject.configure".into(), msg: "model must be lite or full".into() })
}
#[cfg(not(target_arch = "wasm32"))]
fn switch_runtime(s: &mut Session, model: photocraft_ml::Model) -> Result<()> {
    if let Some(old) = s.slot_or_default::<ModelState>().runtime.as_ref() {
        if old.model() == model {
            return Ok(());
        }
        old.unload().map_err(map)?;
    }
    s.slot_or_default_mut::<ModelState>().runtime = Some(Arc::new(photocraft_ml::Runtime::for_model(model).map_err(map)?));
    Ok(())
}
fn choose(s: &mut Session, p: &Value) -> Result<Value> {
    if s.authorize.is_some() {
        return Err(EngineError::Other("model preference writes to application storage; use desktop setup or trusted CLI".into()));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let model = requested_model(p)?;
        if let Some(old) = s.slot_or_default::<ModelState>().runtime.as_ref() {
            old.unload().map_err(map)?;
        }
        photocraft_ml::persist_model(model).map_err(map)?;
        switch_runtime(s, model)?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = p;
        return Err(EngineError::Other("local subject models are unavailable in the browser".into()));
    }
    #[cfg(not(target_arch = "wasm32"))]
    status(s, &json!({}))
}
fn install(s: &mut Session, p: &Value) -> Result<Value> {
    if s.authorize.is_some() {
        return Err(EngineError::Other("model setup writes to application storage; use desktop setup or the trusted CLI".into()));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        configure(s, p)?;
        let model = current_model(s);
        crate::jobs::run(
            s,
            "Download subject model",
            false,
            move |ctx| {
                photocraft_ml::install_model_bundle(
                    model,
                    &|done, total| ctx.progress(done as f32 / total.max(1) as f32, "Downloading subject selection components"),
                    &|| ctx.cancelled(),
                    &|| ctx.commit().map_err(|_| photocraft_ml::MlError::Cancelled),
                )
                .map_err(map)?;
                Ok(())
            },
            |s, ()| status(s, &json!({})),
        )
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (s, p);
        Err(EngineError::Other("local subject models are unavailable in the browser".into()))
    }
}
fn unload(s: &mut Session, _: &Value) -> Result<Value> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(r) = &s.slot_or_default::<ModelState>().runtime {
            r.unload().map_err(map)?;
        }
    }
    status(s, &json!({}))
}
fn remove(s: &mut Session, _: &Value) -> Result<Value> {
    if s.authorize.is_some() {
        return Err(EngineError::Other("model removal writes to application storage; use desktop setup or the trusted CLI".into()));
    }
    unload(s, &json!({}))?;
    #[cfg(not(target_arch = "wasm32"))]
    photocraft_ml::remove(current_model(s)).map_err(map)?;
    status(s, &json!({}))
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn resolve(s: &mut Session, p: &Value) -> Result<Option<Arc<photocraft_ml::Runtime>>> {
    let engine = p.get("engine").and_then(Value::as_str).unwrap_or("auto");
    if !["auto", "model", "classical"].contains(&engine) {
        return Err(EngineError::BadParams { cmd: "select.subject".into(), msg: "engine must be auto, model or classical".into() });
    }
    if engine == "classical" {
        return Ok(None);
    }
    if engine == "model" && s.slot_or_default::<ModelState>().runtime.is_none() {
        s.slot_or_default_mut::<ModelState>().runtime = Some(Arc::new(photocraft_ml::Runtime::new().map_err(map)?));
    }
    let runtime = s.slot_or_default::<ModelState>().runtime.clone();
    match runtime {
        Some(r) if r.present() => Ok(Some(r)),
        _ if engine == "model" => Err(EngineError::Other("Download the subject selection model first.".into())),
        _ => Ok(None),
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn find(runtime: &photocraft_ml::Runtime, sampler: &dyn Sampler, doc: &Document, cpu: bool, ctx: &JobCtx) -> Result<(Option<Region>, Value)> {
    find_in(runtime, sampler, doc, doc.bounds(), cpu, ctx)
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn find_in(
    runtime: &photocraft_ml::Runtime,
    sampler: &dyn Sampler,
    doc: &Document,
    bounds: photocraft_geom::Rect,
    cpu: bool,
    ctx: &JobCtx,
) -> Result<(Option<Region>, Value)> {
    let start = Instant::now();
    let deadline = start + Duration::from_millis(4900);
    let cancel = || ctx.cancelled();
    let check = || {
        if cancel() {
            Err(EngineError::Cancelled)
        } else if Instant::now() >= deadline {
            Err(EngineError::Other("subject selection exceeded its time budget".into()))
        } else {
            Ok(())
        }
    };
    let (w, h) = (bounds.width() as usize, bounds.height() as usize);
    if w == 0 || h == 0 || w.checked_mul(h).is_none_or(|n| n > 160_000_000) {
        return Err(EngineError::Other("image is too large for local subject selection".into()));
    }
    ctx.progress(0.1, "Preparing subject selection");
    check()?;
    let step = photocraft_algo::segment::scale_for(bounds, 4 * 1024 * 1024);
    let rw = w.div_ceil(step);
    let rh = h.div_ceil(step);
    let pixels = sampler.rgba_scaled(bounds, step);
    check()?;
    let source = crate::color_cmds::composite_profile(doc);
    let target = crate::color_cmds::resolve_profile("srgb", Some(doc), None)?;
    let transform = if source.content_hash() != target.content_hash() {
        Some(craft_cms::Transform::new(&source, &target, craft_cms::Intent::RelativeColorimetric, true).map_err(|e| EngineError::Other(e.to_string()))?)
    } else {
        None
    };
    let mut bytes = Vec::with_capacity(rw * rh * 3);
    for (i, pixel) in pixels.iter().enumerate() {
        if i % 65536 == 0 {
            check()?;
        }
        let mut p = *pixel;
        if let Some(t) = &transform {
            let mut out = [0.0; 16];
            t.eval(&p[..3], &mut out).map_err(|e| EngineError::Other(e.to_string()))?;
            p[..3].copy_from_slice(&out[..3]);
        }
        let a = if p[3].is_finite() { p[3].clamp(0.0, 1.0) } else { 0.0 };
        for value in &p[..3] {
            let v = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
            bytes.push(((v * a + 0.5 * (1.0 - a)) * 255.0).round() as u8);
        }
    }
    let image = image::RgbImage::from_raw(rw as u32, rh as u32, bytes).ok_or_else(|| EngineError::Other("invalid subject image dimensions".into()))?;
    let image = image::imageops::resize(&image, 1024, 1024, image::imageops::FilterType::Triangle);
    let mut input = vec![0.0f32; 3 * 1024 * 1024];
    let mean = [0.485, 0.456, 0.406];
    let std = [0.229, 0.224, 0.225];
    for (i, p) in image.pixels().enumerate() {
        for c in 0..3 {
            input[c * 1024 * 1024 + i] = (f32::from(p[c]) / 255.0 - mean[c]) / std[c];
        }
    }
    ctx.progress(0.3, "Running local subject selection");
    let result = runtime.infer(input, cpu, &cancel, deadline).map_err(map)?;
    check()?;
    let alpha = result.logits.iter().map(|x| (255.0 / (1.0 + (-x).exp())).round().clamp(0.0, 255.0) as u8).collect();
    let small = image::GrayImage::from_raw(1024, 1024, alpha).ok_or_else(|| EngineError::Other("invalid subject model output".into()))?;
    let mut mask = image::imageops::resize(&small, w as u32, h as u32, image::imageops::FilterType::Triangle).into_raw();
    ctx.progress(0.85, "Building subject selection");
    for y in (0..h).step_by(32) {
        check()?;
        let y1 = (y + 32).min(h);
        let rgba = sampler.rgba(photocraft_geom::Rect::new(bounds.x0, bounds.y0 + y as i32, bounds.x1, bounds.y0 + y1 as i32));
        for (out, p) in mask[y * w..y1 * w].iter_mut().zip(rgba) {
            // The layer retains its own soft alpha. Multiplying it into its new mask
            // would square existing edge coverage when Remove Background composites it.
            if !p[3].is_finite() || p[3] <= 0.0 {
                *out = 0;
            }
        }
    }
    check()?;
    let region = photocraft_algo::segment::trim_region(Region { bbox: bounds, mask });
    check()?;
    let metadata = json!({"engine":"model","model":runtime.model().id(),"provider":result.provider,"fallback":result.fallback,"loadSeconds":result.load_seconds,"inferenceSeconds":result.forward_seconds,"seconds":start.elapsed().as_secs_f64()});
    Ok((region, metadata))
}
pub fn specs() -> Vec<CommandSpec> {
    fn enabled(_: &Session) -> std::result::Result<(), String> {
        Ok(())
    }
    type Handler = fn(&mut Session, &Value) -> Result<Value>;
    let rows: &[(&str, &str, Handler)] = &[
        ("models.subject.choose", "Choose subject selection model", choose),
        ("models.subject.configure", "Configure subject selection model", configure),
        ("models.subject.status", "Subject selection model status", status),
        ("models.subject.manage", "Subject Selection Setup…", status),
        ("models.subject.install", "Download subject selection model", install),
        ("models.subject.unload", "Release subject selection memory", unload),
        ("models.subject.remove", "Remove subject selection model", remove),
    ];
    rows.iter()
        .map(|(id, label, run)| CommandSpec {
            id,
            label,
            menu: &[],
            shortcut: None,
            params: match *id {
                "models.subject.choose" => r#"{"model":"lite|full"}"#,
                "models.subject.configure" | "models.subject.install" => r#"{"model":"lite|full"?}"#,
                _ => "{}",
            },
            enabled,
            run: *run,
            journal: false,
        })
        .collect()
}
