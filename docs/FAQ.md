# FAQ

## Where does my microphone audio go?

Processed audio stays in memory and travels to the output devices you choose. Recording to your soundboard requires selecting Record and then Save.

## Why is my virtual microphone missing?

Install and enable a virtual cable that exposes a Windows recording device. Route OpenVoiceFX to the cable's playback side. Then select its recording side in the other application's microphone list. The assistant identifies VB-CABLE pairs and also supports manually selected endpoints.

## How can I reduce audio delay?

Begin with 48 kHz and a requested 256-frame buffer. Use the actual callback size and buffer estimate to compare settings. Choose a smaller buffer if it is stable and a larger buffer if you hear dropouts or the diagnostics show misses. Individual effects and inference can add buffering. The displayed value is an estimate based on driver buffers and the live queue.

## Can I import RVC model checkpoints?

OpenVoiceFX accepts the Waveform v1 ONNX interface described in [the model guide](../models/README.md). A checkpoint or multi-stage project needs a compatible export that implements that interface.

## Why do some packages have size limits?

Audio and board readers enforce bounded file and decoded sizes to keep damaged files from exhausting memory. The sound library has no item-count quota. Several sounds can play simultaneously, with a bounded real-time playback pool. The in-memory recorder holds up to five minutes at the engine rate. Save or discard the current clip before starting another recording.

## Can I publish a voice or soundboard?

Export its data package and follow [the contribution guide](../CONTRIBUTING.md). Include the license and provenance of every clip or voice.
