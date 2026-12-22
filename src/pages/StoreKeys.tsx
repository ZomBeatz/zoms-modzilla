// Settings › Accounts: a key of your own for the mod stores that need one (mod.io, CurseForge).
// A key is kept in its own file only you can read; the page only ever learns whether there is one.

import { useEffect, useState } from "react";
import { ExternalLink } from "lucide-react";
import { api, openUrl, type StoreId, type StoreInfo } from "../api";
import type { SettingId } from "../settingsindex";
import { Card, Row } from "./settings/parts";

/** Where each store's key comes from (said here, where it's pasted). */
const FROM: Partial<Record<StoreId, string>> = {
  modio: "Sign in at mod.io, open API Access and make a read-only key. mod.io approves keys, which can take a little while.",
  curseforge: "An API key from CurseForge for Studios, which approves each one.",
};

function KeyRow({ s, onSaved, toast }: { s: StoreInfo; onSaved: (all: StoreInfo[]) => void; toast: (t: string) => void }) {
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const save = async (k: string | null) => {
    setBusy(true);
    try {
      onSaved(await api.saveStoreKey(s.id, k));
      setKey("");
      toast(k ? `Saved your ${s.label} key` : `Forgot your ${s.label} key`);
    } catch (e) {
      toast((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Row
      id={s.id as SettingId}
      title={
        <>
          {s.label} key {s.hasKey && <span className="pill ok">Saved</span>}
        </>
      }
      hint={FROM[s.id]}
      below={
        <span className="secret">
          <input type="password" autoComplete="off" value={key} onChange={(e) => setKey(e.target.value)} onKeyDown={(e) => e.key === "Enter" && key.trim() && void save(key)} placeholder={s.hasKey ? "••••••••" : "Paste the key"} aria-label={`${s.label} key`} />
          <button className="btn" aria-label={`Save the ${s.label} key`} disabled={busy || !key.trim()} onClick={() => void save(key)}>
            Save key
          </button>
          {s.hasKey && (
            <button className="btn danger" aria-label={`Remove the ${s.label} key`} disabled={busy} onClick={() => void save(null)}>
              Remove
            </button>
          )}
        </span>
      }
    >
      {s.keyPage && (
        <button className="btn sm" onClick={() => void openUrl(s.keyPage!).catch((e) => toast((e as Error).message))}>
          <ExternalLink size={13} /> Get a key
        </button>
      )}
    </Row>
  );
}

export function StoreKeys({ toast }: { toast: (t: string) => void }) {
  const [stores, setStores] = useState<StoreInfo[] | null>(null);
  useEffect(() => {
    api.stores().then(setStores, () => setStores([]));
  }, []);
  return (
    <Card title="Other mod stores" note="Thunderstore and GameBanana work without an account. mod.io and CurseForge each need a key of your own, kept on this computer only.">
      {stores?.filter((s) => s.needsKey).map((s) => <KeyRow key={s.id} s={s} onSaved={setStores} toast={toast} />)}
    </Card>
  );
}
