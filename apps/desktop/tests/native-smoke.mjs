// Run against a packaged test instance with WebView2 DevTools bound to 127.0.0.1.
import { chromium } from "playwright";
import { mkdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const url = process.env.OVFX_TEST_CDP ?? "http://127.0.0.1:9333";
const output = process.env.OVFX_TEST_SCREENSHOTS ??
  fileURLToPath(new URL("../../../docs/screenshots", import.meta.url));
await mkdir(output, { recursive: true });
const browser = await chromium.connectOverCDP(url);
const context = browser.contexts()[0];
const page = context.pages().find(tab => !tab.url().includes("#overlay"));
assert.ok(page, "main packaged window was not found");
const errors = [];
page.on("pageerror", error => errors.push(error.message));
const command = (cmd, args = {}) => page.evaluate(([name, payload]) => window.__TAURI_INTERNALS__.invoke(name, payload), [cmd, args]);
const state = async () => command("live");

async function awaitAudio(predicate) {
  const end = Date.now() + 7000;
  let latest;
  do {
    latest = await state();
    if (predicate(latest)) return latest;
    await new Promise(resolve => setTimeout(resolve, 65));
  } while (Date.now() < end);
  throw new Error(`Timed out waiting for audio state: ${JSON.stringify({running:latest?.running,capture:latest?.capturing,error:latest?.error,provider:latest?.provider})}`);
}

async function shot(name, view = page) {
  await view.evaluate(() => document.fonts.ready);
  await view.screenshot({path: path.join(output, name + ".png"), scale:"css", animations:"disabled", timeout:15000});
}

try {
  await page.getByRole("heading", {name:"Studio overview",exact:true}).waitFor();
  const boot = await command("boot");
  const endpoints = await command("devices");
  assert.equal(boot.voices.filter(voice => voice.category !== "custom").length, 25);
  assert.equal(boot.effects.length, 16);
  assert.ok(endpoints.inputs.length > 0 && endpoints.outputs.length > 0);
  assert.ok(boot.runtimeAvailable);
  assert.equal((await state()).capturing, false);

  if (!process.env.OVFX_LAYOUT_ONLY) {
    await command("start_audio");
    const metric = await awaitAudio(live => live.capturing && live.wave.length > 0 && live.blockFrames > 0 && live.inputBlockFrames > 0);
    await command("audio_control",{kind:"mute",value:true});
    await awaitAudio(live => live.muted);
    await command("audio_control",{kind:"mute",value:false});
    await command("audio_control",{kind:"bypass",value:true});
    await awaitAudio(live => live.bypass);
    await command("audio_control",{kind:"bypass",value:false});
    await command("record_begin");
    await awaitAudio(live => live.recording && live.recordingMs >= 150);
    await command("record_cancel");
    await awaitAudio(live => !live.recording);
    const clip = boot.sounds[0];
    await command("play_sound",{id:clip.id});
    await awaitAudio(live => live.playing.includes(clip.id));
    await command("stop_sounds");
    await awaitAudio(live => live.playing.length === 0);
    await command("voice_preview",{effects:boot.voices[0].effects});
    await awaitAudio(live => live.levels[4] > 0.01);
    await command("ai_enable",{enabled:true,settings:{...boot.settings.ai,device:"cpu"}});
    await awaitAudio(live => live.aiEnabled && live.provider === "cpu");
    await command("ai_enable",{enabled:false,settings:boot.settings.ai});
    await awaitAudio(live => !live.aiEnabled && live.provider === null);
    await assert.rejects(() => command("play_sound",{id:"missing-local-sound"}));
    await command("stop_audio");
    await awaitAudio(live => !live.running);
    console.log(`Shipped IPC, 25 voices, 16 effects, native microphone, preview, recording cancel, sound playback, CPU model and device discovery passed. Cable pairs: ${endpoints.cables.length}. Frames in/out: ${metric.inputBlockFrames}/${metric.blockFrames}. Latency estimate: ${metric.latencyMs} ms.`);
  }

  await shot("dashboard");
  const pages = [["Voice Changer","voice-changer"],["AI Voices","ai-voices"],["Voice Lab","voice-lab"],["Soundboard","soundboard"],
    ["Audio Mixer","audio-mixer"],["Community","community"],["Favorites","favorites"],["Settings","settings"]];
  for (const [label,name] of pages) {
    await page.getByRole("navigation").getByRole("link",{name:label,exact:true}).click();
    if (name === "soundboard") {
      await page.getByRole("button",{name:/^Signal Ping /}).click();
      await page.getByRole("img",{name:"Recorded sound envelope"}).waitFor();
    }
    if (name === "community") await page.getByText("Signal Sprite",{exact:true}).waitFor();
    await shot(name);
  }
  await page.getByRole("combobox",{name:"Theme"}).selectOption("light");
  await page.locator("html[data-theme=light]").waitFor();
  await shot("light-mode");
  await page.getByRole("combobox",{name:"Theme"}).selectOption("dark");
  await page.locator("html[data-theme=dark]").waitFor();
  await page.getByRole("button",{name:"Audio setup",exact:true}).click();
  await page.getByRole("dialog",{name:"Audio setup"}).waitFor();
  await shot("onboarding");
  await page.getByRole("button",{name:"Close setup",exact:true}).click();

  const opened = context.waitForEvent("page");
  await page.getByRole("button",{name:"Open mini overlay",exact:true}).click();
  const overlay = await opened;
  await overlay.getByText("Mini control",{exact:true}).waitFor();
  await shot("mini-overlay",overlay);
  await overlay.getByRole("button",{name:"Close window",exact:true}).click();
  assert.deepEqual(errors,[]);
  console.log("Packaged window screenshots saved.");
} finally {
  await command("stop_audio").catch(() => undefined);
  await browser.close();
}
