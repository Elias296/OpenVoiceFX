# Development and testing

The repository is a Cargo workspace with a Vite frontend. Node dependencies are locked in `apps/desktop/package-lock.json`. Use a recent Windows SDK, WebView2 and Node 24 with Rust stable in a developer shell. See the [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

```powershell
cargo fmt --all --check
cargo test --workspace
pwsh -File scripts/prepare-runtime.ps1
$env:OVFX_TEST_ORT = (Resolve-Path apps/desktop/src-tauri/runtime/onnxruntime.dll).Path
cargo test -p voice-conversion
cd apps/desktop
npm ci
npm run build
npm test
npm exec playwright -- install chromium --only-shell
npm run test:e2e
npm run tauri dev
```

The Playwright suite uses a development-only bridge. The packaged binary uses real Tauri IPC. Run the independent hardware tests on an interactive Windows workstation.

```powershell
cargo test -p audio-engine --test windows_audio records_physical_input_and_verifies_native_playback -- --ignored --nocapture
cargo test -p audio-engine --test windows_audio virtual_route_delivers_signal_to_a_second_capture_client -- --ignored --nocapture
```

The first test opens the microphone, emits a short low-level test signal and checks playback using WASAPI loopback. Microphone samples remain in memory. The second needs a real cable pair. To test codec imports, put generated samples in a directory under the names `signal.wav`, `signal.mp3`, `signal.ogg`, and `signal.flac`, set `OVFX_CODEC_FIXTURES` to that directory, and run `cargo test -p soundboard --test codecs`.

## Files and persistence

- `.ovfxvoice` is a schema 1 UTF-8 JSON object containing license, version, localized labels and a typed effect list.
- `.ovfxboard` uses magic `OVFXB001`, a little-endian 32-bit manifest byte size, a UTF-8 JSON manifest, then mono PCM16 blocks as described by its entries. There are no archive paths or scripts. New clip IDs are assigned on import and imported global shortcuts are removed to prevent conflicts.
- `studio.json` is schema 1 and replaced atomically. Clips and models are stored separately. A microphone recording enters app data only after Save.

## Release

From the repository root, prepare the optional CPU runtime and build the Windows setup. Generate a portable ZIP and checksums from the Cargo target directory with `scripts/package-windows.ps1`. CI builds and tests the project, and publishes version tags. Run `scripts/generate-sounds.py` to rebuild the examples and `scripts/train-graphite.py` with NumPy, PyTorch and ONNX to reproduce the included model.
