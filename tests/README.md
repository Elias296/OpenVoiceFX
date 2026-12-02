# Verification entry points

- The Cargo workspace contains effect, data validation, codec, model, mixer and device tests.
- `crates/audio-engine/tests/windows_audio.rs` contains hardware probes for WASAPI and a separately installed virtual cable.
- `apps/desktop/tests` contains Vitest utilities and the Playwright workflow and accessibility suite.
- Follow [Development](../docs/DEVELOPMENT.md) for running the tests and [Verification](../docs/VERIFICATION.md) for recorded results.
