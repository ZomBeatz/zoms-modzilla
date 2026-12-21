// A newer Zom's Modzilla is out: say so once per version, with what's new, and either Update now
// (an AppImage that can replace itself) or the download.

import { useEffect, useState } from "react";
import { Sparkles, X } from "lucide-react";
import { api, on, openUrl } from "./api";

const SEEN = "zoms-modzilla:update-seen";

export function UpdateBanner() {
  const [r, setR] = useState<{ version: string; url: string; notes: string; appImage?: string | null } | null>(null);
  const [canInstall, setCanInstall] = useState(false);
  // null: not started; a number: how far the download is; "ready": in place, used after a restart.
  const [step, setStep] = useState<number | "ready" | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    const off = on<number>("update:progress", (n) => setStep((s) => (typeof s === "number" ? n : s)));
    return () => void off.then((f) => f());
  }, []);
  useEffect(() => {
    // A little after starting, so it never slows the first screen.
    const t = setTimeout(() => {
      api.appUpdate().then(
        (u) => {
          let seen = "";
          try {
            seen = localStorage.getItem(SEEN) ?? "";
          } catch {
            /* shown again next time */
          }
          setCanInstall(u.canInstall);
          if (u.release && u.release.version !== seen) setR(u.release);
        },
        () => {},
      );
    }, 4000);
    return () => clearTimeout(t);
  }, []);
  if (!r) return null;
  const close = () => {
    try {
      localStorage.setItem(SEEN, r.version);
    } catch {
      /* fine */
    }
    setR(null);
  };
  const install = async () => {
    setError("");
    setStep(0);
    try {
      await api.appUpdateInstall();
      setStep("ready");
    } catch (e) {
      setError((e as Error).message ?? String(e));
      setStep(null);
    }
  };
  if (step === "ready")
    return (
      <div className="panel collection-note accent update-banner" role="status">
        <Sparkles size={16} color="var(--zb-accent)" />
        <span className="grow small">
          <b>Zom's Modzilla {r.version} is ready.</b> Restart to use it, or it starts next time. Downloads carry on where they stopped.
        </span>
        <button className="btn sm primary" onClick={() => void api.appRestart()}>
          Restart now
        </button>
        <button className="icon-btn" aria-label="Later" title="Later (it starts next time)" onClick={close}>
          <X size={14} />
        </button>
      </div>
    );
  return (
    <div className="panel collection-note accent update-banner">
      <Sparkles size={16} color="var(--zb-accent)" />
      <span className="grow small">
        <b>Zom's Modzilla {r.version} is out.</b> {r.notes.split("\n").find((l) => l.trim() && !l.startsWith("#"))?.replaceAll("**", "").slice(0, 140)}
        {error && <span className="err-text"> {error}</span>}
      </span>
      <button className="btn sm" onClick={() => void openUrl(r.url)}>
        What's new
      </button>
      {canInstall && (
        <button className="btn sm primary" disabled={step !== null} onClick={() => void install()}>
          {step === null ? "Update now" : step === 0 ? "Updating…" : `Updating… ${step}%`}
        </button>
      )}
      {r.appImage && (!canInstall || error) && (
        <button className="btn sm primary" onClick={() => void openUrl(r.appImage!)}>
          Download
        </button>
      )}
      <button className="icon-btn" aria-label="Not now" title="Not now (until the next version)" onClick={close}>
        <X size={14} />
      </button>
    </div>
  );
}
