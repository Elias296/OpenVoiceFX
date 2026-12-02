# OpenVoiceFX architecture

OpenVoiceFX is a local Windows audio workstation. The MIT-licensed application targets Windows 10 and 11 on x64. Tauri owns the window and IPC. React renders the workspace as static, packaged assets. Rust owns microphone access, the audio graph, files, hotkeys and model execution.

## Signal flow

```text
physical mic / WASAPI → mono SPSC ring → DSP worker → dry / classical / local model
                                                       ↓
Soundboard decoder → prepared voices → mix + peak guard + two independent buses
                                                       ├─ headphones / WASAPI
                                                       └─ virtual cable / WASAPI → another app
```

The audio callbacks convert samples and exchange frames through bounded lock-free queues. File access, device enumeration, chain allocation and model inference stay outside the WASAPI callbacks. The processor follows the primary playback device and uses queue occupancy to make small sample-clock corrections at independent endpoints. Visualization reads an in-memory sample window at a lower cadence than audio processing. Switching off capture closes the CPAL streams. The default local monitor is off.

## Packages

- `audio-effects` implements effect definitions, parameter validation, the factory catalog schema, and DSP.
- `audio-routing` enumerates WASAPI endpoints, recognizes configured cable pairs, and exposes sample format selection.
- `audio-engine` owns the processor, mixer, buses, meter snapshots and stream lifecycle.
- `soundboard` decodes local media, validates board data, and prepares trimmed playback with fades.
- `voice-conversion` owns the optional ONNX runtime, model contract, provider selection, and a bounded inference worker.
- `apps/desktop` contains React and the command boundary. Main and overlay windows have local-only capabilities.

## Data

Versioned JSON is used for settings, preset exchanges and board manifests. Large clips use WAV files in app data. A file dialog or a native file drop authorizes a concrete import. Package readers accept data and validate shape, limits and effect parameters. License and model consent metadata travel with user content where applicable. OpenVoiceFX never sends microphone audio to the catalog or to a model provider.

## Release gate

CI checks formatting, tests and a Windows build. The release checklist also covers installing the NSIS package, validating the virtual cable with a second capture client, and distinguishing buffer estimates from physical loopback measurements. Record dependencies, test outcomes and remaining limits in the repository before publishing a version.
