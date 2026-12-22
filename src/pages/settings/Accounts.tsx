// Settings › Accounts: Nexus Mods, the website's download buttons, other mod stores' keys.

import { useEffect, useState } from "react";
import { Check, ExternalLink, Eye, EyeOff } from "lucide-react";
import { api, isDesktop, openUrl, type LinkStatus } from "../../api";
import type { Ctx } from "../../App";
import { Confirm } from "../../ui";
import { StoreKeys } from "../StoreKeys";
import { Card, Row, Toggle } from "./parts";
import type { SectionProps } from "../Settings";

function NexusKey({ overview, setOverview, toast }: Ctx) {
  const [key, setKey] = useState("");
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [removing, setRemoving] = useState(false);
  const [replacing, setReplacing] = useState(false);
  const user = overview.user;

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
      setReplacing(false);
      toast(`Signed in as ${o.user?.name}`);
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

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
              Replace key…
            </button>
          )}
          <button className="btn sm danger" onClick={() => setRemoving(true)}>
            Remove key
          </button>
        </Row>
      )}
      {(!overview.hasKey || replacing) && (
        <Row
          id={overview.hasKey ? undefined : "nexus"}
          title={overview.hasKey ? "New API key" : "Connect your account"}
          hint={
            <>
              Paste your personal API key: on nexusmods.com it's at the bottom of <b>Settings &gt; API keys</b>. It stays on this computer.{" "}
              <a
                href="https://www.nexusmods.com/settings/api-keys"
                onClick={(e) => {
                  e.preventDefault();
                  void openUrl("https://www.nexusmods.com/settings/api-keys");
                }}
              >
                Open the API keys page <ExternalLink size={11} />
              </a>
            </>
          }
          below={
            <>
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
                <button className="btn primary" disabled={busy || !key.trim()} onClick={save}>
                  {busy ? "Checking…" : "Save key"}
                </button>
                {replacing && (
                  <button
                    className="btn"
                    onClick={() => {
                      setReplacing(false);
                      setKey("");
                      setError("");
                    }}
                  >
                    Cancel
                  </button>
                )}
              </span>
              {error && <span className="err-text small">{error}</span>}
            </>
          }
        />
      )}
      {removing && (
        <Confirm
          title="Remove your API key?"
          body="Zom's Modzilla can't reach your Nexus Mods account until you paste a key again. To get it back, copy it again from nexusmods.com > Settings > API keys."
          action="Remove key"
          onConfirm={async () => {
            setOverview(await api.forgetApiKey());
            toast("The API key was removed from this computer");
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
