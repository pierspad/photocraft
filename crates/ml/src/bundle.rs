//! One-click local setup: verified model, native CPU runtime and native WebGPU plugin.
use crate::{
    Cancel, MlError, Model, install, models_dir,
    native_assets::{self, NativeAsset},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, serde::Serialize)]
pub struct BundleStatus {
    pub supported: bool,
    pub installed: bool,
    pub model_bytes: u64,
    pub download_bytes: u64,
}
fn verified(path: &Path, size: u64, hash: &str) -> bool {
    File::open(path).is_ok_and(|mut f| install::verify(&mut f, size, hash).is_ok())
}
pub fn bundle_status() -> BundleStatus {
    bundle_status_for(crate::selected_model())
}
pub fn bundle_status_for(model: Model) -> BundleStatus {
    let assets = native_assets::platform_assets();
    let installed = models_dir().is_some_and(|root| model_files_present(&root, model));
    BundleStatus {
        supported: assets.is_some(),
        installed,
        model_bytes: model.size_bytes(),
        download_bytes: model.size_bytes() + assets.map_or(0, |(a, b)| a.size + b.size),
    }
}
pub(crate) fn model_files_present(root: &Path, model: Model) -> bool {
    let marker = root.join(model.ready_name());
    let ready = model.ready_content();
    if !fs::metadata(&marker).is_ok_and(|m| m.len() == ready.len() as u64) || !fs::read_to_string(marker).is_ok_and(|s| s == ready) {
        return false;
    }
    let Some((core, _)) = native_assets::platform_assets() else { return false };
    let size = |p: PathBuf, n| fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == n);
    size(root.join(model.file_name()), model.size_bytes()) && size(root.join("runtime").join(core.file_name), core.file_size)
}
pub(crate) fn runtime_paths(root: &Path) -> Result<(PathBuf, Option<PathBuf>), MlError> {
    let (core, gpu) = native_assets::platform_assets().ok_or(MlError::Unsupported)?;
    let core_path = root.join("runtime").join(core.file_name);
    if !verified(&core_path, core.file_size, core.file_sha256) {
        return Err(MlError::Backend("local inference components are missing or damaged; download them again".into()));
    }
    let gpu_path = root.join("runtime").join(gpu.file_name);
    let plugin = verified(&gpu_path, gpu.file_size, gpu.file_sha256).then_some(gpu_path);
    Ok((core_path, plugin))
}
pub fn install_bundle(progress: &dyn Fn(u64, u64), cancel: Cancel<'_>) -> Result<PathBuf, MlError> {
    install_bundle_with_commit(progress, cancel, &|| Ok(()))
}
pub fn install_bundle_with_commit(progress: &dyn Fn(u64, u64), cancel: Cancel<'_>, commit: &dyn Fn() -> Result<(), MlError>) -> Result<PathBuf, MlError> {
    install_model_bundle(Model::BirefnetLite, progress, cancel, commit)
}
pub fn install_model_bundle(
    model: Model,
    progress: &dyn Fn(u64, u64),
    cancel: Cancel<'_>,
    commit: &dyn Fn() -> Result<(), MlError>,
) -> Result<PathBuf, MlError> {
    if crate::models_disabled() {
        return Err(MlError::Backend("local subject models are disabled in this process".into()));
    }
    let (core, gpu) = native_assets::platform_assets().ok_or(MlError::Unsupported)?;
    let root = models_dir().ok_or_else(|| MlError::Download("cannot locate the models folder".into()))?;
    fs::create_dir_all(&root).map_err(io)?;
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(root.join("subject-setup.lock")).map_err(io)?;
    lock.try_lock().map_err(|_| MlError::Download("subject model setup is already running".into()))?;
    let total = model.size_bytes() + core.size + gpu.size;
    install::download(model, &|done, _| progress(done, total), cancel)?;
    let mut offset = model.size_bytes();
    for asset in [core, gpu] {
        if cancel() {
            return Err(MlError::Cancelled);
        }
        install_native(&root, asset, &|done| progress(offset + done, total), cancel)?;
        offset += asset.size;
        progress(offset, total);
    }
    fs::write(root.join("LICENSE-subject-model.txt"), include_str!("../licenses/BiRefNet-LICENSE.txt")).map_err(io)?;
    if cancel() {
        return Err(MlError::Cancelled);
    }
    commit()?;
    let pending = root.join(format!("{}.part", model.ready_name()));
    fs::write(&pending, model.ready_content()).map_err(io)?;
    fs::rename(pending, root.join(model.ready_name())).map_err(io)?;
    Ok(root)
}
fn install_native(root: &Path, asset: &NativeAsset, progress: &dyn Fn(u64), cancel: Cancel<'_>) -> Result<(), MlError> {
    let runtime = root.join("runtime");
    fs::create_dir_all(&runtime).map_err(io)?;
    let target = runtime.join(asset.file_name);
    if verified(&target, asset.file_size, asset.file_sha256) && root.join("notices").join(asset.file_name).join("complete").is_file() {
        progress(asset.size);
        return Ok(());
    }
    let archive_path = runtime.join(format!("{}.zip", asset.file_name));
    if !verified(&archive_path, asset.size, asset.sha256) {
        let _ = fs::remove_file(archive_path.with_extension("onnx.part"));
        install::fetch_into(asset.url, &archive_path, asset.size, asset.sha256, &|done, _| progress(done), cancel)?;
    }
    let mut archive = zip::ZipArchive::new(File::open(&archive_path).map_err(io)?).map_err(|e| MlError::Download(e.to_string()))?;
    let entry = archive.by_name(asset.entry).map_err(|e| MlError::Download(e.to_string()))?;
    let _ = fs::remove_file(target.with_extension("onnx.part"));
    install::install_from(entry, &target, asset.file_size, asset.file_sha256, &|_, _| {}, cancel)?;
    // Preserve every licence and third-party notice in the publisher's archive, without extracting executable Python bindings.
    for index in 0..archive.len() {
        if cancel() {
            return Err(MlError::Cancelled);
        }
        let mut entry = archive.by_index(index).map_err(|e| MlError::Download(e.to_string()))?;
        let name = entry.name().map_err(|e| MlError::Download(e.to_string()))?.into_owned();
        if entry.is_dir() || (!name.contains("/licenses/") && !name.ends_with("ThirdPartyNotices.txt") && !name.ends_with("/LICENSE")) {
            continue;
        }
        if entry.size() > 4 * 1024 * 1024 {
            return Err(MlError::Download("runtime notice exceeds its size limit".into()));
        }
        let Some(relative) = entry.enclosed_name() else { return Err(MlError::Download("invalid runtime notice path".into())) };
        let destination = root.join("notices").join(asset.file_name).join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(io)?;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(io)?;
        let mut file = File::create(destination).map_err(io)?;
        file.write_all(&bytes).map_err(io)?;
    }
    fs::create_dir_all(root.join("notices").join(asset.file_name)).map_err(io)?;
    fs::write(root.join("notices").join(asset.file_name).join("complete"), asset.sha256).map_err(io)?;
    drop(archive);
    let _ = fs::remove_file(archive_path);
    progress(asset.size);
    Ok(())
}
fn io(e: std::io::Error) -> MlError {
    MlError::Download(e.to_string())
}
