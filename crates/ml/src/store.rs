//! Where the model files live. They are never committed or embedded: a build or a user puts them in
//! [`models_dir`] (see `docs/ml.md`).

use std::path::PathBuf;

/// A model the editor can run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Model {
    /// BiRefNet-lite, 1024 px salient-object segmentation (MIT).
    BirefnetLite,
    /// Full Swin-L model, fp16 weights with float32 input/output.
    Birefnet,
}

impl Model {
    pub const ALL: [Self; 2] = [Self::BirefnetLite, Self::Birefnet];
    pub fn id(self) -> &'static str {
        match self {
            Self::BirefnetLite => "lite",
            Self::Birefnet => "full",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "lite" => Some(Self::BirefnetLite),
            "full" => Some(Self::Birefnet),
            _ => None,
        }
    }
    pub fn url(self) -> &'static str {
        match self {
            Self::BirefnetLite => {
                "https://huggingface.co/CoderViking/birefnet-lite-onnx/resolve/dc06453148f01ef4131f17e9b791345e32e8ee78/birefnet-lite-1024.onnx"
            }
            Self::Birefnet => "https://huggingface.co/wonfy/BiRefNet-ONNX-webgpu/resolve/041c6b25157431ac09634955246726ea2614fd0f/onnx/model_fp16.onnx",
        }
    }
    pub fn sha256(self) -> &'static str {
        match self {
            Self::BirefnetLite => "50a57872cc739192446da2a934159f957c81af8b5a161dfda8e3daa51660ca67",
            Self::Birefnet => "f5a69905dd90e6592a8030d3f7d1701d3c8c6bb840515691b2f7aab2e3d4bfd6",
        }
    }
    pub fn licence(self) -> &'static str {
        "MIT"
    }
    pub fn file_name(self) -> &'static str {
        match self {
            Self::BirefnetLite => "birefnet_lite.onnx",
            Self::Birefnet => "birefnet.onnx",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::BirefnetLite => "BiRefNet Lite",
            Self::Birefnet => "BiRefNet Complete",
        }
    }
    pub fn size_bytes(self) -> u64 {
        match self {
            Self::BirefnetLite => 199_681_624,
            Self::Birefnet => 520_175_713,
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ready_name(self) -> &'static str {
        match self {
            Self::BirefnetLite => "subject-model.ready",
            Self::Birefnet => "subject-full.ready",
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn ready_content(self) -> &'static str {
        match self {
            Self::BirefnetLite => "subject-model-v1-50a57872-ort132-webgpu06",
            Self::Birefnet => "subject-model-v1-f5a69905-ort132-webgpu06",
        }
    }
}

/// Preference only: no weights, runtime, device initialization or downloads.
pub fn selected_model() -> Model {
    let read = || -> Option<Model> {
        let path = models_dir()?.join("subject-model-choice");
        if std::fs::metadata(&path).ok()?.len() > 16 {
            return None;
        }
        Model::from_id(std::fs::read_to_string(path).ok()?.trim())
    };
    read().unwrap_or(Model::BirefnetLite)
}
#[cfg(not(target_arch = "wasm32"))]
pub fn persist_model(model: Model) -> Result<(), crate::MlError> {
    use std::fs::{self, OpenOptions};
    let io = |e: std::io::Error| crate::MlError::Backend(e.to_string());
    if models_disabled() {
        return Err(crate::MlError::Backend("local subject models are disabled in this process".into()));
    }
    let root = models_dir().ok_or_else(|| crate::MlError::Backend("cannot locate the models folder".into()))?;
    fs::create_dir_all(&root).map_err(io)?;
    let lock = OpenOptions::new().create(true).truncate(false).write(true).open(root.join("subject-choice.lock")).map_err(io)?;
    lock.try_lock().map_err(|e| crate::MlError::Backend(e.to_string()))?;
    let pending = root.join("subject-model-choice.part");
    fs::write(&pending, model.id()).map_err(io)?;
    fs::rename(pending, root.join("subject-model-choice")).map_err(io)
}

/// The folder models are read from: `PHOTOCRAFT_MODELS_DIR`, else the per-user data folder
/// (`~/Library/Application Support/PhotoCraft/models`, `$XDG_DATA_HOME/photocraft/models`,
/// `%APPDATA%\PhotoCraft\models`). `None` when no home folder is known (or in the browser).
pub fn models_dir() -> Option<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    if let Some(d) = std::env::var_os("PHOTOCRAFT_MODELS_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library").join("Application Support").join("PhotoCraft").join("models"))
    } else if cfg!(windows) {
        var("APPDATA").map(|a| a.join("PhotoCraft").join("models"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share"))).map(|d| d.join("photocraft").join("models"))
    }
}

static MODELS_DISABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Treat every model as missing in this process from now on (tests, fuzzing), so results never
/// depend on what a developer has installed. `PHOTOCRAFT_NO_MODELS` does the same for a shell.
pub fn disable_models() {
    MODELS_DISABLED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether models are switched off by [`disable_models`] or `PHOTOCRAFT_NO_MODELS`.
pub fn models_disabled() -> bool {
    MODELS_DISABLED.load(std::sync::atomic::Ordering::Relaxed) || std::env::var_os("PHOTOCRAFT_NO_MODELS").is_some_and(|v| !v.is_empty() && v != "0")
}

/// The installed file of `model`, if it is there with the published size and SHA-256. A partial
/// or corrupt file is treated as missing rather than handed to the loader. `None` while
/// [`models_disabled`].
pub fn model_path(model: Model) -> Option<PathBuf> {
    if models_disabled() {
        return None;
    }
    installed_in(&models_dir()?, model)
}

fn installed_in(dir: &std::path::Path, model: Model) -> Option<PathBuf> {
    let p = dir.join(model.file_name());
    let meta = std::fs::metadata(&p).ok()?;
    (meta.len() == model.size_bytes() && hash_ok(&p, model, &meta)).then_some(p)
}

/// Whether the file at `p` has `model`'s SHA-256. The hash of a ~200 MB file is computed once
/// per file version, not on every lookup. The version includes the inode and the change time
/// on Unix, which every write, copy-over or rename moves and which a user can't set back, so a
/// replaced file is always hashed again even when its size and modification time match.
#[cfg(not(target_arch = "wasm32"))]
fn hash_ok(p: &std::path::Path, model: Model, meta: &std::fs::Metadata) -> bool {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    type Version = (u64, Option<std::time::SystemTime>, u64, i64, i64);
    static SEEN: OnceLock<Mutex<HashMap<PathBuf, (Version, bool)>>> = OnceLock::new();
    #[cfg(unix)]
    let (ino, ctime, ctime_ns) = {
        use std::os::unix::fs::MetadataExt;
        (meta.ino(), meta.ctime(), meta.ctime_nsec())
    };
    // Windows: no inode or change time; the creation time at least moves when a file is
    // deleted and written anew. Loading re-checks the hash of the bytes it uses either way.
    #[cfg(windows)]
    let (ino, ctime, ctime_ns) = {
        use std::os::windows::fs::MetadataExt;
        (0, i64::try_from(meta.creation_time()).unwrap_or(i64::MAX), 0)
    };
    #[cfg(not(any(unix, windows)))]
    let (ino, ctime, ctime_ns) = (0, 0, 0);
    let version: Version = (meta.len(), meta.modified().ok(), ino, ctime, ctime_ns);
    let seen = SEEN.get_or_init(Default::default);
    if let Ok(map) = seen.lock()
        && let Some(&(v, ok)) = map.get(p)
        && v == version
    {
        return ok;
    }
    let ok = std::fs::File::open(p).is_ok_and(|mut f| crate::install::verify(&mut f, model.size_bytes(), model.sha256()).is_ok());
    if let Ok(mut map) = seen.lock() {
        map.insert(p.to_path_buf(), (version, ok));
    }
    ok
}

#[cfg(target_arch = "wasm32")]
fn hash_ok(_: &std::path::Path, _: Model, _: &std::fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_models_are_missing() {
        disable_models();
        assert!(models_disabled());
        for model in Model::ALL {
            assert_eq!(model_path(model), None);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_same_size_corrupt_file_is_not_installed() -> Result<(), Box<dyn std::error::Error>> {
        struct Temp(PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        // Created exclusively, so a pre-placed directory or symlink can't be reused.
        let path = std::env::temp_dir().join(format!("photocraft-ml-store-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir(&path)?;
        // Guard only what this test created.
        let dir = Temp(path);
        let model = Model::BirefnetLite;
        // Right size, wrong bytes (sparse zeros).
        std::fs::File::create_new(dir.0.join(model.file_name()))?.set_len(model.size_bytes())?;
        assert_eq!(installed_in(&dir.0, model), None);
        Ok(())
    }
}
