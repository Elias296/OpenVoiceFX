# Verification for 0.1.0

## Windows audio and hardware

The Windows 11 x64 test machine used a physical microphone and local WASAPI playback. The hardware probe waited for real input and output callbacks, recorded about half a second in memory, and identified the emitted 997 Hz tone through an independent WASAPI loopback capture. The last run reported about 34 ms of estimated driver and queue latency and 0.004 ms of DSP time per 64-frame block. One earlier run reported about 23 ms estimated latency and a recoverable callback discontinuity. Neither latency value is a measured acoustic round trip.

A second capture client received the 997 Hz test tone from an already installed Steam Streaming Microphone playback/capture pair. The test confirmed the signal through the other endpoint. The signed VB-CABLE setup remains documented and automatically detected. VB-CABLE itself, the listed voice-chat clients and Windows 10 did not have separate hardware test runs.

The bundled Graphite model processed a test waveform on CPU and produced a measurably different signal. A local NVIDIA RTX 4060 test with the optional NVIDIA libraries and Microsoft GPU runtime loaded the CUDA provider and ran the model's three block-size probes. The distributed package includes the CPU runtime. The CUDA prerequisites remain a separate installation.

## Tests and design review

- Eleven passing Rust tests covered the factory voices, clip processing, board integrity, all four audio formats, loopback pairing, limiting, mixer solo, local settings, CPU inference and ONNX validation. Two manual hardware tests covered physical WASAPI input/playback and virtual routing into a separate capture client.
- Three Vitest cases and six Playwright cases passed. Playwright covered keyboard search, the library, soundboard controls, effect ordering, AI, routing, window width, language and theme. Axe reported zero WCAG A/AA violations in the tested dark and light dashboard states. Browser tests use a development-only bridge. The packaged WebView ran a separate test via real IPC.
- Windows global shortcuts started and stopped a looping sound. Native Windows file dialogs passed MP3 import and export/reimport of both a complete soundboard and a voice preset. The native settings command rejected an invalid sample rate.
- The packaged app completed an authorized ONNX import and activated the imported model. It fetched and validated the public GitHub catalog after an explicit refresh. Windows start-up registration was verified and restored to its original off state.
- Reviewed the packaged screens against ten [original design mockups](../design/mockups/README.md). [Screen captures](screenshots) come from the packaged Windows application. The waveform rests on a line while capture is off.
- The Windows installer installed successfully. The installed and portable executables matched the release binary by SHA-256. Both distributions contain the CPU runtime. The NSIS setup and the project binary are unsigned.

## Security and dependencies

Checked the shipped WebView's local CSP, typed command inputs, board size/shape bounds, real hotkey registration and isolated recording behavior. Community data passed strict JSON and PCM parsing. The model reader rejects external tensors, custom domains, training data and unapproved operations before ONNX Runtime. Type-checked and built the production frontend. The dev-only IPC test bridge was absent from the bundled JavaScript.

`npm audit --omit=dev` reported zero vulnerabilities. The OSV lookup of the Cargo lockfile reported RustSec's informational maintenance advisory for an optional Chrono lockfile entry. Cargo showed no active dependency on Chrono in the Windows graph. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)

## Development tooling

Used the installed Tauri setup, architecture, frontend, Rust, security, plugins, release and testing skills, plus UI/UX Pro Max, Web Design Guidelines, React Best Practices and ImageGen. Separate Playwright, GitHub Actions and Superpowers skills were unavailable under the requested names. Native runtime probes, Playwright, axe, Vitest and official tool documentation provided the corresponding checks.
