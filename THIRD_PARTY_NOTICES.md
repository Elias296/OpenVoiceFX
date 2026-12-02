# Third-party notices

OpenVoiceFX is MIT-licensed. Dependencies and tools retain their own licenses. Package and Cargo lockfiles identify the versions used for builds.

| Component | License and source |
| --- | --- |
| Tauri, its official plugins, Wry and Tao | MIT or Apache-2.0. [Tauri repository](https://github.com/tauri-apps/tauri) and [plugins](https://github.com/tauri-apps/plugins-workspace) |
| React, Vite, Tailwind CSS, Vitest | MIT. [React](https://github.com/facebook/react), [Vite](https://github.com/vitejs/vite), [Tailwind](https://github.com/tailwindlabs/tailwindcss), [Vitest](https://github.com/vitest-dev/vitest) |
| TypeScript and Playwright | Apache-2.0. [TypeScript](https://github.com/microsoft/TypeScript), [Playwright](https://github.com/microsoft/playwright) |
| Lucide | ISC. [License](https://github.com/lucide-icons/lucide/blob/main/LICENSE) |
| Geist | SIL OFL-1.1. [Geist](https://github.com/vercel/geist-font) |
| CPAL | Apache-2.0. [CPAL](https://github.com/RustAudio/cpal) |
| rtrb, Serde, Serde JSON, ureq | MIT or Apache-2.0. [rtrb](https://crates.io/crates/rtrb), [Serde](https://serde.rs/), [ureq](https://github.com/algesten/ureq) |
| Symphonia | MPL-2.0. This release uses the unmodified crate source. [Symphonia](https://github.com/pdeljanov/Symphonia) |
| Hound and RustFFT | Apache-2.0 or MIT as stated by [Hound](https://crates.io/crates/hound) and [RustFFT](https://crates.io/crates/rustfft) |
| ort and ONNX Runtime | ort uses MIT or Apache-2.0. Microsoft ONNX Runtime is MIT and carries its own third-party notices. [ort](https://github.com/pykeio/ort), [ONNX Runtime](https://github.com/microsoft/onnxruntime) |
| Windows APIs and WebView2 | External platform components provided by Microsoft. [WebView2 distribution](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) |
| VB-CABLE | Optional external VB-Audio driver. VB-CABLE is donationware under the [vendor's license terms](https://vb-audio.com/Services/licensing.htm). Personal use can start without payment. Download from the vendor. Separate terms may apply to organizational and volume deployments. The installer and portable ZIP do not redistribute this driver. |
| CUDA and cuDNN | Optional external vendor binaries, separately installed under NVIDIA's terms. The CPU runtime and classical path do not need them. |

The CPU runtime distribution carries Microsoft's upstream license and dependency notices alongside its DLLs. The application's release ZIP carries direct JavaScript dependency notices where distributed with the frontend plus this file. Crate license expressions can be audited with Cargo metadata. Every external runtime license remains applicable independently of OpenVoiceFX's MIT license.
