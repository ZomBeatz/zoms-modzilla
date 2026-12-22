// Settings › Accounts: Nexus Mods, the website's download buttons, other mod stores' keys.

import { useEffect, useState } from "react";
import { Check, ExternalLink, Eye, EyeOff, LogIn } from "lucide-react";
import { api, isDesktop, on, openUrl, type LinkStatus, type Overview } from "../../api";
import type { Ctx } from "../../App";
import { Confirm } from "../../ui";
import { StoreKeys } from "../StoreKeys";
import { Card, Row, Toggle } from "./parts";
import type { SectionProps } from "../Settings";

/** Signing in on nexusmods.com, the way Nexus Mods asks public apps to connect: the person
 * allows Zom's Modzilla on the website and the key comes back to this computer by itself. */
function SignIn({ setOverview, toast, again }: Pick<Ctx, "setOverview" | "toast"> & { again?: boolean }) {
  const [waiting, setWaiting] = useState(false);
  const [page, setPage] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    if (!waiting) return;
    const offs = [
      on<Overview>("nexus:signed-in", (o) => {
        setOverview(o);
        setWaiting(false);
        toast(`Signed in as ${o.user?.name ?? "you"}`);
      }),
      on<string>("nexus:sign-in-failed", (why) => {
        setWaiting(false);
        setError(why);
      }),
    ];
    return () => offs.forEach((p) => void p.then((off) => off()));
  }, [waiting]); // eslint-disable-line react-hooks/exhaustive-deps
  const start = async () => {
    setError("");
    setWaiting(true);
    try {
      const url = await api.nexusSignIn();
      setPage(url);
      await openUrl(url);
    } catch (e) {
      setWaiting(false);
      setError((e as Error).message);
    }
  };
  const stop = () => {
    void api.nexusSignInCancel().catch(() => {});
    setWaiting(false);
  };
  return (
    <span className="sign-in">
      <span className="row gap-sm wrap">
        {waiting ? (
          <>
            <span className="muted small">Waiting for you to allow Zom's Modzilla on nexusmods.com…</span>
            {page && (
              <button className="btn sm" onClick={() => void openUrl(page).catch((e) => toast((e as Error).message))}>
                <ExternalLink size={13} /> Open the page again
              </button>
            )}
            <button className="btn sm" onClick={stop}>
              Cancel
            </button>
          </>
        ) : (
          <button className="btn primary" onClick={() => void start()}>
            <LogIn size={15} /> {again ? "Sign in again" : "Sign in with Nexus Mods"}
          </button>
        )}
      </span>
      {error && <span className="err-text small">{error}</span>}
    </span>
  );
}

/** A personal API key, pasted by hand. Nexus Mods allows these only while an app is being
 * tested, so it's tucked away for testers. */
function TesterKey({ setOverview, toast, open, onDone }: Pick<Ctx, "setOverview" | "toast"> & { open: boolean; onDone?: () => void }) {
  const [key, setKey] = useState("");
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  // A shown key hides again after 30 seconds.
  useEffect(() => {
    if (!show) return;
    const t = window.setTimeout(() => setShow(false), 30000);
    return () => window.clearTimeout(t);
  }, [show]);

  const save = async () => {
    setBusy(true);
    setError("");
    try {
      const o = await api.setApiKey(key);
      setOverview(o);
      setKey("");
      onDone?.();
      toast(`Signed in as ${o.user?.name}`);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <details className="tester-key" open={open}>
      <summary className="small muted">For testers: paste a personal API key</summary>
      <p className="small muted">
        Nexus Mods allows personal keys only while an app is being tested. Yours is at the bottom of <b>Settings &gt; API keys</b> on nexusmods.com, and it stays on this computer.{" "}
        <a
          href="https://www.nexusmods.com/settings/api-keys"
          onClick={(e) => {
            e.preventDefault();
            void openUrl("https://www.nexusmods.com/settings/api-keys");
          }}
        >
          Open the API keys page <ExternalLink size={11} />
        </a>
      </p>
      <span className="secret">
        <input
          type={show ? "text" : "password"}
          autoComplete="off"
          spellCheck={false}
          placeholder="Paste your personal API key"
          aria-label="Nexus Mods API key"
          value={key}
          onChange={(e) => setKey(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && key.trim() && void save()}
        />
        <button className="icon-btn" aria-label={show ? "Hide the key" : "Show the key"} onClick={() => setShow(!show)}>
          {show ? <EyeOff size={16} /> : <Eye size={16} />}
        </button>
        <button className="btn" disabled={busy || !key.trim()} onClick={save}>
          {busy ? "Checking…" : "Save key"}
        </button>
      </span>
      {error && <span className="err-text small">{error}</span>}
    </details>
  );
}

function NexusKey({ overview, setOverview, toast }: Ctx) {
  const [removing, setRemoving] = useState(false);
  const [replacing, setReplacing] = useState(false);
  const user = overview.user;
  const ready = !!overview.ssoReady;

  return (
    <>
      {overview.hasKey && (
        <Row
          id="nexus"
          title={user ? <>Signed in as {user.name} {user.isPremium ? <span className="pill accent">Premium</span> : <span className="pill">Free account</span>}</> : "Checking the key…"}
          hint={overview.limits.dailyRemaining != null ? `${overview.limits.dailyRemaining.toLocaleString()} requests left today, ${overview.limits.hourlyRemaining?.toLocaleString()} this hour. Your key stays on this computer.` : undefined}
        >
          <button className="btn sm" onClick={() => api.refreshAccount().then(setOverview, (e) => toast((e as Error).message))}>
            Check again
          </button>
          {!replacing && (
            <button className="btn sm" onClick={() => setReplacing(true)}>
              {ready ? "Sign in again…" : "Replace key…"}
            </button>
          )}
          <button className="btn sm danger" onClick={() => setRemoving(true)}>
            Sign out
          </button>
        </Row>
      )}
      {(!overview.hasKey || replacing) && (
        <Row
          id={overview.hasKey ? undefined : "nexus"}
          title={overview.hasKey ? "Sign in again" : "Connect your account"}
          hint={
            ready
              ? "Sign in on nexusmods.com and allow Zom's Modzilla. Your key comes back to this computer and stays here, and you can take it back on the website any time."
              : "Signing in with Nexus Mods is on its way: Nexus Mods registers each public app first. Until then, testers can paste a personal API key."
          }
          below={
            <>
              {ready && <SignIn setOverview={setOverview} toast={toast} again={overview.hasKey} />}
              <TesterKey setOverview={setOverview} toast={toast} open={!ready} onDone={() => setReplacing(false)} />
              {replacing && (
                <span>
                  <button className="btn sm" onClick={() => setReplacing(false)}>
                    Cancel
                  </button>
                </span>
              )}
            </>
          }
        />
      )}
      {removing && (
        <Confirm
          title="Sign out of Nexus Mods?"
          body="Zom's Modzilla forgets its key and can't reach your Nexus Mods account until you sign in again."
          action="Sign out"
          onConfirm={async () => {
            setOverview(await api.forgetApiKey());
            toast("Signed out: the key was removed from this computer");
          }}
          onClose={() => setRemoving(false)}
        />
      )}
    </>
  );
}

function Links({ toast }: Ctx) {
  const [status, setStatus] = useState<LinkStatus | null>(null);
  useEffect(() => {
    api.linkStatus().then(setStatus, () => setStatus(null));
  }, []);
  return (
    <Row
      id="links"
      hint={
        status?.ours
          ? "Mod manager download on nexusmods.com sends files here, even when the app is closed. If your browser asks which program to use, pick Zom's Modzilla and tick “Always”."
          : status?.other
            ? `Another program opens them now (${status.other}). Zom's Modzilla can take them over, so Mod manager download on nexusmods.com sends files here.`
            : undefined
      }
    >
      {status?.ours ? (
        <span className="pill ok">
          <Check size={12} /> Set up
        </span>
      ) : (
        <button
          className="btn sm primary"
          onClick={() =>
            api.registerLinks().then(
              (s) => {
                setStatus(s);
                toast("Zom's Modzilla now opens Nexus Mods links");
              },
              (e) => toast((e as Error).message),
            )
          }
        >
          Set up
        </button>
      )}
    </Row>
  );
}

export function AccountsSection({ ctx, save }: SectionProps) {
  const s = ctx.overview.settings;
  return (
    <>
      <Card title="Nexus Mods">
        <NexusKey {...ctx} />
        <Links {...ctx} />
        <Toggle id="saver" on={!!s.requestSaver} onChange={(on) => save({ requestSaver: on })} />
        {isDesktop && (
          <Toggle
            id="keyring"
            on={!!s.keyInKeyring}
            onChange={async (on) => {
              if (await save({ keyInKeyring: on })) ctx.toast(on ? "The key is in your desktop keyring now" : "The key is back in a file only you can read");
            }}
          />
        )}
      </Card>
      <StoreKeys toast={ctx.toast} />
    </>
  );
}
