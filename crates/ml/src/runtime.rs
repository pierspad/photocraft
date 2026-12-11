//! Persistent Rust worker isolates the native runtime and makes cancellation/deadlines bounded.
use crate::{MlError, Model, models_dir};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};
pub const WORKER_FLAG: &str = "--subject-model-worker";
pub const SIDE: usize = 1024;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Inference {
    pub provider: String,
    pub fallback: Option<String>,
    pub load_seconds: f64,
    pub forward_seconds: f64,
    #[serde(skip)]
    pub logits: Vec<f32>,
}
struct Worker {
    child: Option<Child>,
    input: mpsc::Sender<(bool, Vec<f32>)>,
    replies: mpsc::Receiver<Result<Inference, MlError>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            if !matches!(child.try_wait(), Ok(Some(_))) {
                let _ = std::thread::Builder::new().name("subject-worker-reaper".into()).spawn(move || {
                    let _ = child.wait();
                });
            }
        }
    }
}
pub struct Runtime {
    root: PathBuf,
    model: Model,
    worker: Mutex<Option<Worker>>,
}
impl Runtime {
    pub fn new() -> Result<Self, MlError> {
        Self::for_model(crate::selected_model())
    }
    pub fn for_model(model: Model) -> Result<Self, MlError> {
        Ok(Self { root: models_dir().ok_or_else(|| MlError::Backend("cannot locate the models folder".into()))?, model, worker: Mutex::new(None) })
    }
    pub fn model(&self) -> Model {
        self.model
    }
    pub fn present(&self) -> bool {
        !crate::models_disabled() && crate::bundle::model_files_present(&self.root, self.model)
    }
    pub fn loaded(&self) -> bool {
        self.worker.try_lock().is_ok_and(|w| w.is_some())
    }
    pub fn unload(&self) -> Result<(), MlError> {
        let mut guard = self.worker.try_lock().map_err(|_| MlError::Backend("subject selection is currently using the model".into()))?;
        *guard = None;
        Ok(())
    }
    pub fn infer(&self, input: Vec<f32>, cpu: bool, cancel: &(dyn Fn() -> bool + Sync), deadline: Instant) -> Result<Inference, MlError> {
        if input.len() != 3 * SIDE * SIDE || input.iter().any(|v| !v.is_finite()) {
            return Err(MlError::BadInput("invalid subject model input".into()));
        }
        let mut guard = loop {
            check(cancel, deadline)?;
            match self.worker.try_lock() {
                Ok(g) => break g,
                Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
                Err(_) => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        if guard.is_none() {
            *guard = Some(start(&self.root, self.model)?);
        }
        let result = (|| {
            check(cancel, deadline)?;
            let worker = guard.as_mut().ok_or_else(|| MlError::Backend("subject worker did not start".into()))?;
            worker.input.send((cpu, input)).map_err(|_| MlError::Backend("the local subject inference worker stopped".into()))?;
            loop {
                check(cancel, deadline)?;
                match worker.replies.recv_timeout(Duration::from_millis(10)) {
                    Ok(r) => return r,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(_) => return Err(MlError::Backend("the local subject inference worker stopped".into())),
                }
            }
        })();
        if result.is_err() {
            *guard = None;
        }
        result
    }
}
fn check(cancel: &dyn Fn() -> bool, deadline: Instant) -> Result<(), MlError> {
    if cancel() {
        Err(MlError::Cancelled)
    } else if Instant::now() >= deadline {
        Err(MlError::TimedOut)
    } else {
        Ok(())
    }
}
fn start(root: &std::path::Path, model: Model) -> Result<Worker, MlError> {
    let exe = std::env::current_exe().map_err(io)?;
    let mut child = Command::new(exe)
        .arg(WORKER_FLAG)
        .env("PHOTOCRAFT_SUBJECT_WORKER_ROOT", root)
        .env("PHOTOCRAFT_SUBJECT_WORKER_MODEL", model.id())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(io)?;
    let mut pipe = child.stdin.take().ok_or_else(|| MlError::Backend("cannot open the subject worker input".into()))?;
    let mut output = child.stdout.take().ok_or_else(|| MlError::Backend("cannot open the subject worker output".into()))?;
    let (input, requests) = mpsc::channel::<(bool, Vec<f32>)>();
    if let Err(error) = std::thread::Builder::new().name("subject-model-input".into()).spawn(move || {
        for (cpu, values) in requests {
            let bytes: Vec<u8> = values.into_iter().flat_map(f32::to_le_bytes).collect();
            if pipe.write_all(&[u8::from(cpu)]).and_then(|_| pipe.write_all(&bytes)).and_then(|_| pipe.flush()).is_err() {
                break;
            }
        }
    }) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io(error));
    }
    let (send, replies) = mpsc::channel();
    std::thread::Builder::new()
        .name("subject-model-output".into())
        .spawn(move || {
            loop {
                let r = read_reply(&mut output);
                let failed = r.is_err();
                if send.send(r).is_err() || failed {
                    break;
                }
            }
        })
        .map_err(|error| {
            let _ = child.kill();
            let _ = child.wait();
            io(error)
        })?;
    Ok(Worker { child: Some(child), input, replies })
}
fn read_reply(output: &mut impl Read) -> Result<Inference, MlError> {
    let mut size = [0; 4];
    output.read_exact(&mut size).map_err(io)?;
    let n = u32::from_le_bytes(size) as usize;
    if n > 16 * 1024 {
        return Err(MlError::Backend("invalid subject worker reply".into()));
    }
    let mut header = vec![0; n];
    output.read_exact(&mut header).map_err(io)?;
    let value: serde_json::Value = serde_json::from_slice(&header).map_err(|e| MlError::Backend(e.to_string()))?;
    if let Some(error) = value.get("error").and_then(serde_json::Value::as_str) {
        return Err(MlError::Backend(error.to_owned()));
    }
    let mut meta: Inference = serde_json::from_value(value).map_err(|e| MlError::Backend(e.to_string()))?;
    let mut bytes = vec![0; SIDE * SIDE * 4];
    output.read_exact(&mut bytes).map_err(io)?;
    meta.logits = bytes.as_chunks::<4>().0.iter().map(|p| f32::from_le_bytes(*p)).collect();
    if meta.logits.iter().any(|v| !v.is_finite()) {
        return Err(MlError::Backend("the subject model returned non-finite values".into()));
    }
    Ok(meta)
}
pub(crate) fn write_reply(output: &mut impl Write, result: Result<Inference, MlError>) -> Result<(), MlError> {
    let (header, logits) = match result {
        Ok(r) => (serde_json::to_vec(&r).map_err(|e| MlError::Backend(e.to_string()))?, r.logits),
        Err(e) => (serde_json::to_vec(&serde_json::json!({"error":e.to_string()})).map_err(|e| MlError::Backend(e.to_string()))?, Vec::new()),
    };
    output.write_all(&(header.len() as u32).to_le_bytes()).map_err(io)?;
    output.write_all(&header).map_err(io)?;
    let bytes: Vec<u8> = logits.into_iter().flat_map(f32::to_le_bytes).collect();
    output.write_all(&bytes).map_err(io)?;
    output.flush().map_err(io)
}
fn io(e: std::io::Error) -> MlError {
    MlError::Backend(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_hostile_and_truncated_worker_replies() {
        assert!(read_reply(&mut &u32::MAX.to_le_bytes()[..]).is_err());
        let mut truncated = Vec::new();
        write_reply(&mut truncated, Ok(Inference { provider: "CPU".into(), fallback: None, load_seconds: 0.0, forward_seconds: 0.0, logits: vec![] })).unwrap();
        assert!(read_reply(&mut &truncated[..]).is_err());
        let mut invalid = Vec::new();
        write_reply(
            &mut invalid,
            Ok(Inference { provider: "CPU".into(), fallback: None, load_seconds: 0.0, forward_seconds: 0.0, logits: vec![f32::NAN; SIDE * SIDE] }),
        )
        .unwrap();
        assert!(read_reply(&mut &invalid[..]).is_err());
    }
    #[test]
    fn propagates_worker_errors_without_reading_pixel_payload() {
        let mut reply = Vec::new();
        write_reply(&mut reply, Err(MlError::Backend("unavailable device".into()))).unwrap();
        assert_eq!(read_reply(&mut &reply[..]).unwrap_err(), MlError::Backend("unavailable device".into()));
    }
    #[test]
    fn expired_or_cancelled_inference_does_not_launch_a_worker() {
        let runtime = Runtime { root: PathBuf::from("unused"), model: Model::BirefnetLite, worker: Mutex::new(None) };
        let input = vec![0.0; 3 * SIDE * SIDE];
        assert_eq!(runtime.infer(input.clone(), true, &|| false, Instant::now()).unwrap_err(), MlError::TimedOut);
        assert_eq!(runtime.infer(input, true, &|| true, Instant::now() + Duration::from_secs(5)).unwrap_err(), MlError::Cancelled);
        assert!(!runtime.loaded());
    }
}
