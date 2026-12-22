// Newer versions of Zom's Modzilla: the banner when one is out (once per version), and the
// Settings › New versions section with the version you have, Check now and Update now. Both use
// the same state, so pressing Update now in one shows its progress in the other.

import { useEffect, useReducer } from "react";
import { CheckCircle2, Download, RefreshCw, Sparkles, X } from "lucide-react";
import { api, on, openUrl } from "./api";
import { when } from "./format";

const SEEN = "zoms-modzilla:update-seen";

type Info = Awaited<ReturnType<typeof api.appUpdate>>;
/** null: not started; a number: how far the download is (percent); "ready": in place, used after a restart. */
type Step = number | "ready" | null;

const state: { info: Info | null; checking: boolean; step: Step; error: string } = { info: null, checking: false, step: null, error: "" };
const subs = new Set<() => void>();
const set = (p: Partial<typeof state>) => {
  Object.assign(state, p);
  subs.forEach((f) => f());
};
let listening = false;

function useUpdate() {
  const [, render] = useReducer((n: number) => n + 1, 0);
  useEffect(() => {
    subs.add(render);
    if (!listening) {
      listening = true;
      void on<number>("update:progress", (n) => typeof state.step === "number" && set({ step: n }));
    }
    return () => void subs.delete(render);
  }, []);
  return state;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Asks whether there's a newer version: `now` asks GitHub straight away (Check now). */
export async function checkUpdate(now: boolean) {
  if (state.checking) return;
  set({ checking: true, error: "" });
  try {
    const info = await api.appUpdate(now);
    set({ info, error: info.error ?? "" });
  } catch (e) {
    set({ error: message(e) });
  } finally {
    set({ checking: false });
  }
}

async function installUpdate() {
  set({ error: "", step: 0 });
  try {
    await api.appUpdateInstall();
    set({ step: "ready" });
  } catch (e) {
    set({ error: message(e), step: null });
  }
}

/** Update now, its progress, and Restart now once it's in place. */
function UpdateButtons({ primary }: { primary?: boolean }) {
  const s = useUpdate();
  const r = s.info?.release;
  if (!r) return null;
  if (s.step === "ready")
    return (
      <button className="btn sm primary" onClick={() => void api.appRestart()}>
        <RefreshCw size={13} /> Restart now
      </button>
    );
  const download = !s.info?.canInstall || (!!s.error && s.step === null);
  return (
    <>
      {s.info?.canInstall && (
        <button className={`btn sm${primary ? " primary" : ""}`} disabled={s.step !== null} onClick={() => void installUpdate()}>
          <Download size={13} /> {s.step === null ? "Update now" : s.step === 0 ? "Updating…" : `Updating… ${s.step}%`}
        </button>
      )}
      {download && (
        <button className={`btn sm${primary && !s.info?.canInstall ? " primary" : ""}`} onClick={() => void openUrl(r.appImage && s.info?.canInstall ? r.appImage : r.url)}>
          Download
        </button>
      )}
    </>
  );
}

export function UpdateBanner() {
  const s = useUpdate();
  useEffect(() => {
    // A little after starting, so it never slows the first screen.
    const t = setTimeout(() => void checkUpdate(false), 4000);
    return () => clearTimeout(t);
  }, []);
  const r = s.info?.release;
  let seen = "";
  try {
    seen = localStorage.getItem(SEEN) ?? "";
  } catch {
    /* shown again next time */
  }
  // Once it's being installed, it stays until it's done, even if "Not now" was pressed before.
  if (!r || (r.version === seen && s.step === null)) return null;
  const close = () => {
    try {
      localStorage.setItem(SEEN, r.version);
    } catch {
      /* fine */
    }
    set({});
  };
  return (
    <div className="panel collection-note accent update-banner" role="status">
      <Sparkles size={16} color="var(--zb-accent)" />
      <span className="grow small">
        {s.step === "ready" ? (
          <>
            <b>Zom's Modzilla {r.version} is ready.</b> Restart to use it, or it starts next time. Downloads carry on where they stopped.
          </>
        ) : (
          <>
            <b>Zom's Modzilla {r.version} is out.</b> {r.notes.split("\n").find((l) => l.trim() && !l.startsWith("#"))?.replaceAll("**", "").slice(0, 140)}
          </>
        )}
        {s.error && <span className="err-text"> {s.error}</span>}
      </span>
      {s.step !== "ready" && (
        <button className="btn sm" onClick={() => void openUrl(r.url)}>
          What's new
        </button>
      )}
      <UpdateButtons primary />
      {s.step === null || s.step === "ready" ? (
        <button className="icon-btn" aria-label="Not now" title="Not now (until the next version)" onClick={close}>
          <X size={14} />
        </button>
      ) : null}
    </div>
  );
}

/** Settings › New versions: the version you have, whether there's a newer one, Check now. */
export function VersionStatus({ version }: { version: string }) {
  const s = useUpdate();
  useEffect(() => {
    if (!state.info && !state.checking) void checkUpdate(false);
  }, []);
  const r = s.info?.release;
  const at = s.info?.checkedAt;
  return (
    <div className="version-status">
      <div className="row gap-sm wrap">
        {r ? <Sparkles size={16} color="var(--zb-accent)" /> : at ? <CheckCircle2 size={16} color="var(--zb-ok)" /> : null}
        <span className="grow">
          <b>Zom's Modzilla {version}</b>
          {" · "}
          {s.info?.flatpak
            ? "Flathub keeps it up to date."
            : r
              ? s.step === "ready"
                ? `${r.version} is ready: restart to use it.`
                : `${r.version} is out.`
              : at
                ? "You have the newest version."
                : "Not checked yet."}
          {at && !s.info?.flatpak && <span className="muted small"> Checked {when(at)}.</span>}
        </span>
        {r && s.step !== "ready" && (
          <button className="btn sm" onClick={() => void openUrl(r.url)}>
            What's new
          </button>
        )}
        <UpdateButtons primary />
        {!s.info?.flatpak && s.step === null && (
          <button className="btn sm" disabled={s.checking} onClick={() => void checkUpdate(true)}>
            <RefreshCw size={13} className={s.checking ? "spin" : undefined} /> {s.checking ? "Checking…" : "Check now"}
          </button>
        )}
      </div>
      {s.error && <p className="err-text small">{s.error}</p>}
      {r && !s.info?.canInstall && !s.info?.flatpak && (
        <p className="muted small">This copy (a .deb, .rpm or a build of your own) can't replace itself: download the new version and install it over this one. Your mods and settings stay.</p>
      )}
    </div>
  );
}
