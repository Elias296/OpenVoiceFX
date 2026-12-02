# Windows installation

The Windows x64 setup is a per-user NSIS installer. The portable ZIP runs without an OpenVoiceFX installation. Extract it into a writable folder and run `OpenVoiceFX.exe`. The `.portable` marker sends project data to the adjacent `data` folder. Installed builds use the per-user Windows local app data directory.

[OpenVoiceFX Releases](https://github.com/Elias296/OpenVoiceFX/releases) includes SHA-256 checksums. The installer and portable binary are unsigned project builds. Windows may show a SmartScreen prompt. Verify the SHA-256 hash of your download against the published release before proceeding. The audio driver has its own signature and installer. Leave Windows driver-signature enforcement enabled. [Microsoft driver-signing policy](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-)

OpenVoiceFX uses Microsoft Edge WebView2. When the runtime is present, the classic app and the included CPU voice run offline. The NSIS installer downloads WebView2 only if required. For an offline installation on a machine that lacks it, install Microsoft's Evergreen Standalone Installer first. [Microsoft WebView2 distribution](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)

## Virtual microphone

OpenVoiceFX sends its processed signal to an existing **Windows playback endpoint**. The cable driver exposes the opposite **recording endpoint** to other applications.

1. Get the signed standard **VB-CABLE** driver directly from VB-Audio. That separate driver uses donationware terms, with personal use available without payment. Check the vendor's terms for business or volume use. [VB-CABLE download](https://vb-audio.com/Cable/) · [VB-Audio licensing](https://vb-audio.com/Services/licensing.htm)
2. Follow the vendor's installation instructions, including administrator approval and restart if required.
3. In OpenVoiceFX, choose your physical microphone and headphones under **Audio setup**. On the Routing step, use the detected cable or choose its playback endpoint **CABLE Input**.
4. Start the microphone. Keep monitoring off unless you are wearing headphones. Use **Send test sound to cable** and confirm that the receiving application shows a signal.
5. In your receiving application, choose **CABLE Output** as the microphone. Set playback to your usual headphones.

| Destination | Device selection |
| --- | --- |
| Discord | Choose the cable recording device under Voice & Video. Use Mic Test. [Discord Mic Test](https://support.discord.com/hc/en-us/articles/360020641332-Mic-Testing) |
| OBS Studio | Add an Audio Input Capture source and choose the cable recording device. [OBS audio sources](https://obsproject.com/kb/audio-sources) |
| Steam, Fortnite, Minecraft voice mods, Roblox | Choose the cable recording device in the voice or game settings. For a game that only reads the default input, use Windows sound settings before opening the game. Voice chat availability may depend on the game, server or platform. |
| Microsoft Teams | Choose the cable as the microphone in device settings and run the test call where available. |
| Browser applications | Grant the site permission to use a microphone and choose the cable device in the site's audio settings. |

Device selectors and default-device behavior vary by app. Games and VoIP apps may apply their own noise suppression or automatic gain. If a valid test tone reaches the app but a voice preset is cut off, inspect those controls. To avoid a routing loop, keep the cable separate from the monitoring output and avoid feeding its recording endpoint back into its playback endpoint.

OpenVoiceFX can also detect the playback and capture pair for an existing Steam Streaming Microphone. Select the playback side in OpenVoiceFX and the input side in the receiving app. This option uses a driver installed by Steam, under Steam's own terms. If the receiving meter clips, lower the **Virtual Mic** mixer gain and check the Windows recording gain for that device.

## Local AI

Release builds include the pinned x64 ONNX Runtime CPU DLLs. Select **AI Voices → Graphite → Enable model**. Start the microphone and leave **Voice effect** enabled.

For CUDA, use a matching ONNX Runtime GPU Windows x64 distribution and install the compatible CUDA and cuDNN runtime components. Place the matching `onnxruntime.dll`, `onnxruntime_providers_shared.dll` and CUDA provider DLLs in `runtime/cuda` next to OpenVoiceFX. Restart and select **Auto**. OpenVoiceFX tries CUDA and falls back to CPU when that provider cannot load. The AI page displays the provider activated for the live engine. [ONNX Runtime CUDA dependencies](https://onnxruntime.ai/docs/execution-providers/CUDA-ExecutionProvider.html)

The ONNX contract, dataset generation and supported model shapes are in [the model guide](../models/README.md).
