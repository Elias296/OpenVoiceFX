# OpenVoiceFX

OpenVoiceFX is a local voice-changing and soundboard workstation for Windows. The source is MIT-licensed. There is no account, advertising, subscription or telemetry.

[Download for Windows](https://github.com/Elias296/OpenVoiceFX/releases) · [Installation](docs/INSTALL.md) · [Architecture](docs/ARCHITECTURE.md) · [Deutsch](docs/DE.md)

![OpenVoiceFX studio with the Robot voice and signal monitoring](docs/screenshots/dashboard.png)

## In the studio

- **25 classical voices.** Apply them to the live microphone or preview them on headphones using an original synthetic voice sample. Bypass switches to the dry microphone.
- **Voice Lab.** Combine 16 configurable Rust effects, reorder them by dragging or using the buttons, audition the draft and exchange versioned preset files.
- **Soundboard.** Read WAV, MP3, OGG Vorbis and FLAC. Play sounds together, set global shortcuts, route clips individually, or trim them with fades. Microphone recordings are held in memory until you save them.
- **Audio Mixer.** Adjust six channels with gain, meters, mute and solo. The live inspector shows the microphone waveform, FFT, system load and estimated buffer latency.
- **Local AI.** The Graphite model uses exclusively original procedural training samples. The optional ONNX runtime imports compatible waveform models, with CPU and optional CUDA providers.
- **Community.** Browse the included catalog offline. For updates, explicitly refresh the catalog from this repository. Preset and soundboard files contain data only.

## Quick start

1. Install the Windows x64 setup or extract the portable archive into a writable directory.
2. Open **Audio setup**, select your physical microphone and headphones, then start the microphone.
3. Select a voice. Turn on **Monitoring** to hear it locally when using headphones.
4. For voice chat, install a compatible signed virtual cable separately and use its recording endpoint in the target application. See [the routing guide](docs/INSTALL.md#virtual-microphone).

## Build from source

Use Windows 10 or 11 x64, Node 24, current stable MSVC Rust (1.95 or later), Visual C++ build tools, Windows SDK and WebView2.

```powershell
cargo test --workspace
pwsh -File scripts/prepare-runtime.ps1
cd apps/desktop
npm ci
npm test
npm exec playwright -- install chromium --only-shell
npm run test:e2e
npm run tauri build -- --bundles nsis
```

Preparation of the CPU runtime is optional when building the classic app. The release includes the runtime. See [Development](docs/DEVELOPMENT.md), [Verification](docs/VERIFICATION.md), [FAQ](docs/FAQ.md), [Roadmap](docs/ROADMAP.md), [third-party notices](THIRD_PARTY_NOTICES.md) and [MIT license](LICENSE).
