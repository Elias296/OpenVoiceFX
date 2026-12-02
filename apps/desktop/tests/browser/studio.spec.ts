import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import type { Boot, Devices, Effect, Live, Preset } from "../../src/types";
import { readFileSync } from "node:fs";
const presets = JSON.parse(readFileSync(new URL("../../../../presets/voices/factory.json", import.meta.url), "utf8"));
const community = JSON.parse(readFileSync(new URL("../../../../presets/voices/community.json", import.meta.url), "utf8"));

const boot: Boot = {
  settings: {
    route: {input:null,monitor:null,cable:null,sampleRate:48000,bufferSize:256},
    language:"en",theme:"dark",tray:false,autostart:false,bypass:false,onboardingDone:false,selectedVoice:"robot",
    ai:{id:"graphite",pitch:0,quality:"fast",device:"auto"},
    stopHotkey:null,mix:[1,1,1,0.8,0.65,0.95].map(volume=>({volume,mute:false,solo:false})),
  },
  voices:presets as Preset[], favorites:[], recent:[], runtimeAvailable:true, portable:false, warning:null,
  models:[{id:"graphite",name:"Graphite",license:"MIT"}],
  effects:[
    {kind:"pitch",name:"Pitch shift",de:"Pitch-Shifting",parameters:[{name:"Semitones",de:"Halbtöne",unit:"st",min:-18,max:18,step:0.1,default:4}]},
    {kind:"vocoder",name:"Vocoder",de:"Vocoder",parameters:[{name:"Carrier",de:"Träger",unit:"Hz",min:50,max:440,step:1,default:105}]},
    {kind:"ringModulator",name:"Ring modulator",de:"Ringmodulator",parameters:[]},
    {kind:"compressor",name:"Compressor",de:"Kompressor",parameters:[]},
  ],
  sounds:[{id:"signal-ping",name:"Signal Ping",category:"Essentials",license:"MIT",durationMs:720,volume:0.72,
    startMs:0,endMs:720,fadeInMs:0,fadeOutMs:0,looped:false,favorite:false,local:true,cable:true,hotkey:null}],
};
const devices: Devices = {
  inputs:[{id:"wasapi:mic",name:"Test Input",isDefault:true,isVirtual:false},{id:"wasapi:capture",name:"CABLE Output",isDefault:false,isVirtual:true}],
  outputs:[{id:"wasapi:headphones",name:"Test Headphones",isDefault:true,isVirtual:false},{id:"wasapi:cable",name:"CABLE Input",isDefault:false,isVirtual:true}],
  cables:[{name:"CABLE Output",playback:"wasapi:cable",capture:"wasapi:capture"}],
};
const idle: Live = {
  running:false,capturing:false,cableOpen:false, inputName:null,outputName:null,cableName:null,
  sampleRate:null,blockFrames:null,latencyMs:null,dspMs:null,xruns:0,levels:[0,0,0,0,0,0],wave:[],spectrum:[],
  playing:[],recording:false,recordingMs:0,feedbackGuard:false,provider:null,modelDrops:0,error:null,
  system:{cpu:null,gpu:null},muted:false,monitoring:false,bypass:false,aiEnabled:false,
};

test.beforeEach(async({page})=>{
  await page.addInitScript(({data,inputs,status,catalog})=>{
    window.__OVFX_TEST__ = async<T>(command:string,args:Record<string,unknown>={})=>{
      const c = <Value,>(key:string) => args[key] as Value;
      if (command==="devices") return structuredClone(inputs) as T;
      if (command==="live") return structuredClone(status) as T;
      if (command==="community_catalog") return {catalog,online:!!args.refresh} as T;
      switch(command) {
        case "select_voice": data.settings.selectedVoice=c<string>("id"); break;
        case "toggle_favorite": {
          const id=c<string>("id");
          data.favorites=data.favorites.includes(id)?data.favorites.filter(item=>item!==id):[...data.favorites,id]; break;
        }
        case "start_audio": status.capturing=true; status.running=true; status.cableOpen=!!data.settings.route.cable; break;
        case "stop_audio": status.capturing=false; status.running=false; status.monitoring=false; break;
        case "audio_control": {
          const key=c<string>("kind");
          if(key==="mute") status.muted=c<boolean>("value");
          if(key==="monitor") status.monitoring=c<boolean>("value");
          if(key==="bypass") {status.bypass=c<boolean>("value");data.settings.bypass=status.bypass;}
          break;
        }
        case "play_sound": status.playing.push(c<string>("id")); break;
        case "stop_sound": status.playing=status.playing.filter(id=>id!==c<string>("id")); break;
        case "stop_sounds": status.playing=[]; break;
        case "sound_wave": return Array.from({length:80},(_,i)=>(i%7)/12) as T;
        case "edit_sound": data.sounds[0]=c<Boot["sounds"][number]>("sound"); break;
        case "record_begin": status.running=true; status.capturing=true; status.recording=true; status.recordingMs=300; break;
        case "record_save": status.recording=false; data.sounds.push({...data.sounds[0],id:"recorded",name:c<string>("name")}); break;
        case "record_cancel": status.recording=false; break;
        case "save_settings": data.settings=c<Boot["settings"]>("settings"); break;
        case "set_autostart": data.settings.autostart=c<boolean>("enabled"); break;
        case "set_stop_hotkey": data.settings.stopHotkey=c<string>("value"); break;
        case "ai_enable": status.aiEnabled=c<boolean>("enabled"); status.provider=status.aiEnabled?"cpu":null; data.settings.ai=c<Boot["settings"]["ai"]>("settings"); break;
        case "save_voice": {
          const preset={...c<Preset>("preset"),id:"custom-created",category:"custom"};
          data.voices.push(preset);
          return preset as T;
        }
        case "show_overlay": location.hash="overlay"; break;
        case "boot": case "voice_preview": case "draft_voice": case "cable_tone": break;
        default: throw new Error(`The test does not implement ${command}`);
      }
      return structuredClone(data) as T;
    };
  },{data:boot,inputs:devices,status:idle,catalog:community});
  await page.goto("/");
});

test("voice search, select, favorite, start, monitor and bypass",async({page})=>{
  await page.getByRole("navigation").getByRole("link",{name:"Voice Changer"}).click();
  await page.keyboard.press("Control+k");
  const search=page.getByRole("searchbox",{name:"Search studio"});
  await expect(search).toBeFocused();
  await search.fill("alien");
  await page.getByRole("button",{name:"Select Alien",exact:true}).click();
  await expect(page.getByRole("combobox",{name:"Active voice"})).toHaveValue("alien");
  await page.getByRole("button",{name:"Favorite Alien",exact:true}).click();
  await page.getByRole("navigation").getByRole("link",{name:"Favorites"}).click();
  await expect(page.getByRole("heading",{name:"Alien",exact:true})).toBeVisible();
  await page.getByRole("button",{name:"Start microphone",exact:true}).click();
  await page.getByRole("switch",{name:"Monitoring"}).click();
  await expect(page.getByRole("switch",{name:"Monitoring"})).toHaveAttribute("aria-checked","true");
  await page.getByRole("switch",{name:"Voice effect"}).click();
  await expect(page.getByRole("switch",{name:"Voice effect"})).toHaveAttribute("aria-checked","false");
  await page.getByRole("button",{name:"Stop microphone",exact:true}).click();
  await expect(page.getByRole("button",{name:"Start microphone",exact:true})).toBeVisible();
});

test("effect reorder, parameter, save and draft audition",async({page})=>{
  await page.getByRole("navigation").getByRole("link",{name:"Voice Lab"}).click();
  await page.getByRole("button",{name:"Move Vocoder down"}).click();
  const chain=page.getByRole("region",{name:"Effect chain"});
  await expect(chain.getByRole("listitem").first()).toContainText("Ring modulator");
  await page.getByRole("combobox",{name:"Effect type"}).selectOption("pitch");
  await page.getByRole("button",{name:"Add effect",exact:true}).click();
  await page.getByRole("slider",{name:"Semitones"}).press("ArrowRight");
  await page.getByRole("textbox",{name:"Preset name"}).fill("QA Voice");
  await page.getByRole("switch",{name:"Use draft on microphone"}).click();
  await expect(page.getByRole("switch",{name:"Use draft on microphone"})).toHaveAttribute("aria-checked","true");
  await page.getByRole("button",{name:"Save",exact:true}).click();
  await expect(page.getByText("Voice saved.")).toBeVisible();
  await page.getByRole("button",{name:"Use saved voice"}).click();
  await expect(page.getByRole("combobox",{name:"Active voice"})).toHaveValue("custom-created");
});

test("soundboard playback, settings, recording and shortcuts",async({page})=>{
  await page.getByRole("navigation").getByRole("link",{name:"Soundboard"}).click();
  await page.getByRole("button",{name:"Play Signal Ping"}).click();
  await expect(page.getByRole("button",{name:"Stop Signal Ping"})).toBeVisible();
  await page.getByRole("button",{name:"Stop all",exact:true}).click();
  await expect(page.getByRole("button",{name:"Play Signal Ping"})).toBeVisible();
  await page.getByRole("button",{name:/^Signal Ping Essentials$/}).click();
  await page.getByRole("textbox",{name:"Global shortcut"}).fill("Ctrl+Alt+1");
  await page.getByRole("spinbutton",{name:"Fade in (ms)"}).fill("12");
  await page.getByRole("button",{name:"Save sound"}).click();
  await expect(page.getByText("Ctrl+Alt+1",{exact:true})).toBeVisible();
  await page.getByRole("button",{name:"Record",exact:true}).click();
  await page.getByRole("textbox",{name:"Recording name"}).fill("New recording");
  await page.getByRole("button",{name:"Start recording"}).click();
  await page.getByRole("button",{name:"Save recording"}).click();
  await expect(page.getByRole("button",{name:/^New recording Essentials$/})).toBeVisible();
});

test("settings language, light mode, audio setup and mini overlay",async({page})=>{
  await page.getByRole("button",{name:"Audio setup",exact:true}).click();
  const dialog=page.getByRole("dialog",{name:"Audio setup"});
  await dialog.getByRole("combobox",{name:"Physical microphone"}).selectOption("wasapi:mic");
  await dialog.getByRole("button",{name:"Next"}).click();
  await dialog.getByRole("button",{name:"Use detected cable"}).click();
  await dialog.getByRole("button",{name:"Next"}).click();
  await expect(dialog.getByText(/choose “CABLE Output”/)).toBeVisible();
  await dialog.getByRole("button",{name:"Finish setup"}).click();
  await expect(dialog).toHaveCount(0);
  await page.getByRole("navigation").getByRole("link",{name:"Settings"}).click();
  await page.getByRole("combobox",{name:"Theme"}).selectOption("light");
  await expect(page.locator("html")).toHaveAttribute("data-theme","light");
  await page.getByRole("combobox",{name:"Language"}).selectOption("de");
  await expect(page.getByRole("heading",{name:"Einstellungen",exact:true})).toBeVisible();
  await page.getByRole("button",{name:"Mini-Overlay öffnen"}).click();
  await expect(page.getByText("Mini-Steuerung")).toBeVisible();
});

test("AI provider, mixer, catalog and responsive keyboard layout",async({page})=>{
  const nav=page.getByRole("navigation");
  await nav.getByRole("link",{name:"AI Voices"}).click();
  await page.getByRole("button",{name:"Enable model"}).click();
  await expect(page.getByText("CPU",{exact:true}).first()).toBeVisible();
  await nav.getByRole("link",{name:"Audio Mixer"}).click();
  await page.getByRole("button",{name:"Solo Virtual Mic"}).click();
  await expect(page.getByRole("button",{name:"Solo Virtual Mic"})).toHaveAttribute("aria-pressed","true");
  await nav.getByRole("link",{name:"Community"}).click();
  await page.getByRole("button",{name:"Refresh catalog"}).click();
  await expect(page.getByText("GitHub catalog",{exact:true})).toBeVisible();
  await page.setViewportSize({width:740,height:580});
  await expect(nav.getByRole("link",{name:"Settings"})).toBeVisible();
  await expect.poll(async()=>page.evaluate(()=>document.documentElement.scrollWidth)).toBe(740);
});

test("dashboard accessibility in dark and light mode",async({page})=>{
  await expect(page.getByRole("heading",{name:"Studio overview",exact:true})).toBeVisible();
  const checks=()=>new AxeBuilder({page}).withTags(["wcag2a","wcag2aa","wcag21a","wcag21aa"]).analyze();
  expect((await checks()).violations).toEqual([]);
  await page.getByRole("navigation").getByRole("link",{name:"Settings"}).click();
  await page.getByRole("combobox",{name:"Theme"}).selectOption("light");
  await page.getByRole("navigation").getByRole("link",{name:"Home"}).click();
  expect((await checks()).violations).toEqual([]);
});
