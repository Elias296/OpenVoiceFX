import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import type { Boot, Devices, Settings, Translate } from "./types";
import { emptyDevices, native, refreshLive, studioDefaults, subscribeNative } from "./native";

type Runner = <T>(command: string, args?: Record<string, unknown>, accept?: (data: T) => void) => Promise<T | undefined>;
interface StudioContext {
  data: Boot;
  devices: Devices;
  t: Translate;
  busy: boolean;
  message: { text: string; error: boolean } | null;
  report: (text: string, error?: boolean) => void;
  dismiss: () => void;
  run: Runner;
  sync: (command: string, args?: Record<string, unknown>) => Promise<Boot | undefined>;
  reload: () => Promise<Boot | undefined>;
  settings: (settings: Settings) => Promise<Boot | undefined>;
  scan: () => Promise<void>;
}
const Context = createContext<StudioContext | null>(null);

export function Studio({ children }: { children: ReactNode }) {
  const [data, setData] = useState(studioDefaults);
  const [devices, setDevices] = useState(emptyDevices);
  const [count, setCount] = useState(0);
  const [message, setMessage] = useState<StudioContext["message"]>(null);

  const report = useCallback((text: string, error = false) => setMessage({text,error}), []);
  const dismiss = useCallback(() => setMessage(null), []);
  const run = useCallback<Runner>(async (command, args, accept) => {
    setCount(n => n + 1);
    try {
      const result = await native<never>(command, args);
      accept?.(result);
      void refreshLive();
      return result;
    } catch (error) {
      report(error instanceof Error ? error.message : String(error), true);
      return undefined;
    } finally { setCount(n => n - 1); }
  }, [report]);

  const sync = useCallback((command: string,args?: Record<string, unknown>) => run<Boot>(command,args,setData), [run]);
  const reload = useCallback(() => sync("boot"), [sync]);
  const scan = useCallback(async () => { await run<Devices>("devices",undefined,setDevices); }, [run]);
  const settings = useCallback((value: Settings) => sync("save_settings",{settings:value}), [sync]);
  useEffect(() => {
    void reload();
    void scan();
    void refreshLive();
    let timer: ReturnType<typeof setTimeout>;
    let closed = false;
    const poll = async () => {
      if (document.visibilityState === "visible") await refreshLive();
      if (!closed) timer = setTimeout(poll, 85);
    };
    timer = setTimeout(poll,85);
    const scans = setInterval(() => {
      if (document.visibilityState === "visible") void native<Devices>("devices").then(result => {
        setDevices(previous => JSON.stringify(previous) === JSON.stringify(result) ? previous : result);
      }).catch(() => undefined);
    }, 6500);
    const changed = subscribeNative("studio-changed", () => { void reload(); });
    const error = subscribeNative("studio-error", text => report(text,true));
    return () => { closed=true; clearTimeout(timer); clearInterval(scans); changed(); error(); };
  },[reload,scan,report]);

  const { theme, language } = data.settings;
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.lang = language;
  },[theme,language]);

  const text = useCallback<Translate>((en,de) => language === "de" ? de : en, [language]);
  const value = useMemo<StudioContext>(() => ({
    data, devices, t:text, busy:count>0, message, dismiss, report, run, sync, reload, settings, scan
  }),[data,devices,text,count,message,dismiss,report,run,sync,reload,settings,scan]);

  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export function useStudio() {
  const value = useContext(Context);
  if (!value) throw new Error("Missing studio context");
  return value;
}
