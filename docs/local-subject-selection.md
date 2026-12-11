# Local subject selection

Desktop setup: choose **Select → Subject Selection Setup…**, then **Download**. The first Select Subject or Remove Background use also offers setup, with an option to keep using the built-in method for the current session. No image is uploaded; setup downloads public model/runtime files only after the explicit download action. Cancel a download and retry later. The same setup window releases model memory or removes the downloaded model.

The setup offers Lite (recommended) and Complete. Choice persists without loading weights; switching releases the old worker. The initial choice is BiRefNet Lite at 1024×1024, with soft selection coverage retained at document resolution. It serves Select Subject and Remove Background; normal selection modes, layer masks, undo and subsequent editing remain available. It is not inpainting or generative fill. A segmentation confidence map is not a physically calibrated hair matting model.

The model is loaded lazily in a persistent Rust subprocess. Startup does not load weights or initialize inference devices. Later requests reuse the process/session; **Release model memory** terminates it. WebGPU is preferred when the native plugin finds a GPU; CPU is the fallback. Model inference and preparation have a 4.9-second deadline; expiration or cancellation terminates the worker and leaves the document unchanged. Very slow hardware may fail within this budget rather than silently return an inferior or partial mask. Installation is outside the selection budget. A model can still misidentify subjects: preserve the original layer and edit its selection/mask when necessary.

Application integration, download, preprocessing, lifecycle and IPC are Rust. `ort` calls native ONNX Runtime and its native WebGPU plugin (C/C++ internally); no Python interpreter or Python application dependency is required. Native components are isolated from the editor process. The web/Wasm build keeps built-in selection and reports explicit model requests as unsupported.

## Headless workflow

```sh
photocraft-cli run --new '{"width":32,"height":32}' --cmd models.subject.install
photocraft-cli run photo.jpg --cmd models.subject.configure --cmd select.subject --params '{"engine":"model","device":"auto"}'
photocraft-cli run photo.jpg --cmd models.subject.configure --cmd layer.removeBackground --params '{"engine":"model"}' --out cutout.png
```

`engine` accepts `auto`, `model`, `classical`; `device` accepts `auto`, `cpu`. Configure enables automatic use of an installed model without loading it. Desktop configures this at startup. A fresh headless session remains deterministic with the built-in method until configured or explicitly asked for `model`. Results report provider, fallback reason, load and inference times. Model lifecycle commands are non-journalled. Untrusted MCP sessions can use an already installed model but cannot install/remove models or persist model choice in application files outside their file roots; use desktop setup or trusted CLI for installation.

## Storage and packaging

Default storage is the per-user PhotoCraft data directory under `models`; `PHOTOCRAFT_MODELS_DIR` overrides it for deployment/testing. Complete weights add 520.2 MB and share the native runtime; Lite Linux x86_64 downloads approximately 235 MB: 199.7 MB model plus compressed native components. Platform manifests cover Linux x86_64/aarch64, Windows x86_64/aarch64 and macOS aarch64; only Linux x86_64 has been exercised locally. Linux runtime requires glibc 2.28; macOS runtime requires macOS 14. Packaging can preinstall the exact verified bundle using the same installer during staging, then ship that bundle with notices and ready marker. Do not initialize inference at editor startup or include model bytes in the Rust executable.

Files are pinned by revision, size and SHA-256; downloads use temporary files, cancellation, inactivity timeouts and exclusive locks. An installation is advertised as ready only after all assets are verified and published. Native runtime libraries and weight files are verified again before loading. Native archives are publisher wheel ZIPs: only pinned native libraries and license/third-party notices are extracted, never Python bindings. Missing/invalid GPU components fall back to CPU; invalid core/weights cause an actionable error.

## Provenance

- Official model: [ZhengPeng7/BiRefNet_lite](https://huggingface.co/ZhengPeng7/BiRefNet_lite), MIT. Official weights SHA256 `4417d89795250e698c3cb0ae8df15743810065f646f48a694fdfa7ca052d0815`.
- Static efficient export: [CoderViking/birefnet-lite-onnx](https://huggingface.co/CoderViking/birefnet-lite-onnx), revision `dc06453148f01ef4131f17e9b791345e32e8ee78`; `birefnet-lite-1024.onnx`, SHA256 `50a57872cc739192446da2a934159f957c81af8b5a161dfda8e3daa51660ca67`. GridSample export avoids the costly GatherND/ScatterND expansion in another export tested.
- Complete export: [wonfy/BiRefNet-ONNX-webgpu](https://huggingface.co/wonfy/BiRefNet-ONNX-webgpu), MIT, revision `041c6b25157431ac09634955246726ea2614fd0f`, `onnx/model_fp16.onnx`, SHA256 `f5a69905dd90e6592a8030d3f7d1701d3c8c6bb840515691b2f7aab2e3d4bfd6`. FP16 weights, float32 input/output.
- ONNX Runtime 1.32.0 and `onnxruntime-ep-webgpu` 0.6.0 publisher archives from PyPI, MIT; all platform/archive/inner-file hashes and URLs are recorded in `crates/ml/src/native_assets.rs`.
- Rust `ort` 2.0.0-rc.15, MIT/Apache-2.0; reqwest, tokio, sha2 and zip have permissive licenses. Distribution preserves upstream third-party notices.
- Model store and verified-download routines were adapted from PhotoCraft [PR #8231](https://github.com/storytold/photocraft/pull/8231), head `4b5a490f0cf6011d0f5a7503cba86910275566b1`. This local experiment overlaps existing PRs #8231 and #7918; it is not a new submitted PR. Runtime/backend/lifecycle changes need coordination before proposing upstream work.

## Native release results and readiness

Linux Ryzen 7 5800X / Radeon RX 7800 XT 16 GB: 452 test images per model through actual Rust release engine. Lite mean IoU 87.09%, Complete 87.61%, frozen classical baseline 57.26%. Selection command p95: Lite 1.00 s, Complete 1.41 s. 24 independent first-use trials with fresh Mesa shader caches and warm OS file caches: Lite 1.64–2.22 s, Complete 2.13–3.67 s. Cold engine timing excludes process launch/final apply; corpus timing includes selection command apply. No startup preload. Basic graph optimizations on GPU reduce session setup; CPU retains Level3.

These are automatic reference masks, not certified human truth; test images were previously observed and upstream training overlap is unknown. Some images lose subject parts: recall falls >10 percentage points versus baseline on 46 Lite and 42 Complete images. No universal improvement claim. No local training or threshold fitting; runtime settings were tuned.

DRM reported approximately 7.0 GiB Lite / 7.6 GiB Complete worker VRAM allocations/reservations; worker host RSS peaks approximately 359 / 661 MiB. GPU live tensor memory is not isolated by that method. Low-memory devices remain unvalidated. CPU fallback exists: one first-use Lite CPU test completed in 3.67 s, while Complete hit the deadline. Successful completion within five seconds on all CPUs is not promised. The deadline preserves the document on failure.

ML/engine/UI/authorization tests, Clippy, layering, command coverage, headless parity, Wasm and panic sweep passed. Release round-trip proof verifies layer mask editing, save/reopen, and original RGBA unchanged. Remaining upstream work: maintainer coordination with #8231/#7918, Windows/macOS/low-memory execution and download validation, native GPU allocation profiling, reproducible export maintenance, real desktop accessibility review. No PR has been submitted.

## Matched CPU / GPU comparison — 2026-12-11

AMD Ryzen 7 5800X (8 cores / 16 threads), 32 GB RAM, Radeon RX 7800 XT 16 GB; Linux RADV. Actual release Rust engine, same pinned weights and same photos on both devices, one first/warm pair per combination. Original dimensions below were read from the image files; none are invented. The neural input is always 1×3×1024×1024. First = new process/private fresh Mesa shader cache; warm = close/reopen same image, same loaded session, selection cache not reused. OS file cache warm. Ordinary desktop activity remains; our own release compiler was suspended for the entire comparison and resumed afterwards. These examples are not population percentiles. Times cover selection RPC and apply, excluding file open/process launch/export. All successful GPU runs explicitly report WebGPU.

| Photo | Original size | Model | CPU first / warm | GPU first / warm |
|---|---:|---|---:|---:|
| 003442 | 1024×683 | Lite | 4.05 s / 2.97 s | 1.72 s / 0.72 s |
| 003442 | 1024×683 | Complete | timeout (4.9 s deadline) / — | 2.34 s / 1.08 s |
| 003053 | 2400×1597 | Lite | timeout (4.9 s deadline) / — | 2.19 s / 1.33 s |
| 003053 | 2400×1597 | Complete | timeout (4.9 s deadline) / — | 2.91 s / 1.65 s |
| 003266 | 768×1024 | Lite | 4.26 s / 3.17 s | 1.67 s / 0.79 s |
| 003266 | 768×1024 | Complete | timeout (4.9 s deadline) / — | 2.41 s / 1.12 s |
| 003207 | 2000×1500 | Lite | 4.44 s / 3.52 s | 2.06 s / 1.21 s |
| 003207 | 2000×1500 | Complete | timeout (4.9 s deadline) / — | 2.75 s / 1.51 s |
| 003187 | 768×1024 | Lite | 4.05 s / 3.13 s | 1.64 s / 0.78 s |
| 003187 | 768×1024 | Complete | timeout (4.9 s deadline) / — | 2.34 s / 1.09 s |
| 003331 | 1024×718 | Lite | 3.88 s / 3.29 s | 1.65 s / 0.77 s |
| 003331 | 1024×718 | Complete | timeout (4.9 s deadline) / — | 2.32 s / 1.08 s |

CPU first-use failures are the enforced 4.9-second worker budget, not successful inference times; no warm result is invented after the worker is killed. Five of six Lite CPU first uses passed, all six Complete CPU first uses timed out; all twelve GPU first uses passed. This does not support a universal CPU-under-five-seconds promise. GPU reduces latency at the cost of GPU allocations; energy consumption was not measured. The backend executes the same model, rather than providing a different semantic selection technique; numerical output differences remain possible.

Current tract documents CPU plus Metal/CUDA GPU backends, so describing tract itself as CPU-only would be wrong; #8231's implementation uses its CPU path. OpenVINO's GPU plugin is primarily documented around Intel GPUs; it is not established by this study as a faster backend for this Radeon. No matched tract/OpenVINO benchmark was run. Compare compatibility, graph support, native dependency distribution, latency and memory rather than choosing an unconditional winner. Sources: [tract overview](https://github.com/sonos/tract/blob/main/doc/overview.md), [OpenVINO GPU](https://docs.openvino.ai/2026/openvino-workflow/running-inference/inference-devices-and-modes/gpu-device.html).
