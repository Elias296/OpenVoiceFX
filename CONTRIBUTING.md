# Contributing to OpenVoiceFX

Open an issue for reproducible problems or propose a focused pull request. Include the Windows version, the device class, the engine rate and requested buffer when reporting audio behavior. Attach a synthetic audio fixture if needed.

Run the commands in [Development](docs/DEVELOPMENT.md). Changes to the audio path should exercise synthetic inputs or the Windows hardware probes. Changes to package readers need malformed-input and roundtrip coverage.

## Publish community content

Export an `.ovfxvoice` or `.ovfxboard` from the app. Add a voice's JSON object to the public catalog in `presets/voices/community.json`. For a board, add a catalog entry with its stable ID and put the file at `presets/soundboards/<id>.ovfxboard`. Provide version and SPDX-style license information plus provenance for included assets. The catalog accepts data packages without scripts, executable programs or external model references. Use original material or material you have permission to distribute.

Code and original bundled content are contributed under the repository's [MIT license](LICENSE). Explain third-party notices when submitting content under another compatible license.
