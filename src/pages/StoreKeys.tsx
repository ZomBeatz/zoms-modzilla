// Settings › Mod stores: which stores Browse can use, and a key of your own for the ones that
// need one (mod.io, CurseForge). A key is kept in its own file only you can read; the page only
// ever learns whether there is one.

import { useEffect, useState } from "react";
import { ExternalLink } from "lucide-react";
import { api, openUrl, type StoreId, type StoreInfo } from "../api";
import { keyHelp } from "./StoreBrowse";

function KeyRow({ s, onSaved, toast }: { s: StoreInfo; onSaved: (all: StoreInfo[]) => void; toast: (t: string) => void }) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const save = async (k: string | null) => {
    setBusy(true);
    try {
      onSaved(await api.saveStoreKey(s.id as StoreId, k));
      setKey("");
      toast(k ? `Saved your ${s.label} key` : `Forgot your ${s.label} key`);
    } catch (e) {
      toast((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="store-key">
      <div className="what">
        <b>
          {s.label} key {s.hasKey ? <span className="pill ok">saved</span> : <span className="pill">none</span>}
        </b>
        <span className="muted small">{keyHelp(s.id)}</span>
      </div>
      <div className="row gap-sm wrap">
        <input className="grow" type="password" autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} placeholder={s.hasKey ? "••••••••" : "paste the key"} aria-label={`${s.label} key`} />
        <button className="btn primary" aria-label={`Save the ${s.label} key`} disabled={busy || !key.trim()} onClick={() => void save(key)}>
          Save
        </button>
        {s.hasKey && (
          <button className="btn" aria-label={`Remove the ${s.label} key`} disabled={busy} onClick={() => void save(null)}>
            Remove
          </button>
        )}
        {s.keyPage && (
          <button className="btn" onClick={() => void openUrl(s.keyPage!).catch((e) => toast((e as Error).message))}>
            <ExternalLink size={14} /> Get a key
          </button>
        )}
      </div>
    </div>
  );
}

export function StoreKeys({ toast }: { toast: (t: string) => void }) {
  const [stores, setStores] = useState<StoreInfo[] | null>(null);
  useEffect(() => {
    api.stores().then(setStores, () => setStores([]));
  }, []);
  return (
    <div className="panel">
      <h2 className="h3">Mod stores</h2>
      <p className="lead">
        Browse shows mods from Nexus Mods, Thunderstore, GameBanana, mod.io and CurseForge. Thunderstore and GameBanana need no account. mod.io and CurseForge each need a key of your own, kept on this computer only. Mods from any store go into the same library and profiles.
      </p>
      {stores === null ? <p className="muted small">Loading…</p> : stores.filter((s) => s.needsKey).map((s) => <KeyRow key={s.id} s={s} onSaved={setStores} toast={toast} />)}
    </div>
  );
}
