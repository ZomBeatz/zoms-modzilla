// Adding a game: Nexus Mods and Thunderstore games Steam has installed here (one click), a
// search over every game on both, or typing one in by hand. Thunderstore needs no account, so
// its games can be added with no Nexus Mods key at all.

import { useEffect, useMemo, useState } from "react";
import { Gamepad2, Plus, Search } from "lucide-react";
import { api, type Game, type TsListed } from "../api";
import { Dialog } from "../ui";

type Catalog = Awaited<ReturnType<typeof api.gameCatalog>>;

/** Names compared without case, punctuation or ™ marks. */
const norm = (s: string) => s.toLowerCase().replace(/[™®©]/g, "").replace(/[^a-z0-9]+/g, "");

/** Steam's install that is this Nexus Mods game, if any ("The Elder Scrolls V: Skyrim Special
 * Edition" is "Skyrim Special Edition"). */
export function steamMatch(nexusName: string, installed: Catalog["installed"]) {
  const n = norm(nexusName);
  if (n.length < 3) return undefined;
  return installed.find((a) => norm(a.name) === n) ?? (n.length >= 8 ? installed.find((a) => norm(a.name).endsWith(n)) : undefined);
}

/** The short name a Thunderstore game is added under: Nexus Mods' when it's there too (so both
 * stores work for it), otherwise Thunderstore's own. */
export function tsDomain(t: TsListed, nexus: { domain: string; name: string }[]) {
  const n = norm(t.name);
  return nexus.find((g) => norm(g.name) === n)?.domain ?? t.label;
}

/** Thunderstore games Steam has installed that aren't on the list yet (by Steam number, or by
 * name), leaving out ones the Nexus Mods list above already offers. */
export function tsReady(ts: TsListed[], cat: Catalog, games: Game[], offered: string[]) {
  const haveIds = new Set(games.map((g) => g.steamAppId).filter(Boolean));
  const haveNames = new Set([...games.map((g) => norm(g.name)), ...offered.map(norm)]);
  return ts
    .map((t) => ({ t, steam: cat.installed.find((a) => (t.steam != null && a.appId === t.steam) || norm(a.name) === norm(t.name)) }))
    .filter((x) => x.steam && !haveIds.has(x.steam.appId) && !haveNames.has(norm(x.t.name)));
}

export function AddGame({ games, onClose, onAdded, onManual, toast }: { games: Game[]; onClose: () => void; onAdded: () => void; onManual: () => void; toast: (t: string) => void }) {
  const [cat, setCat] = useState<Catalog | null>(null);
  const [error, setError] = useState("");
  const [q, setQ] = useState("");
  const [busy, setBusy] = useState("");
  const [ts, setTs] = useState<TsListed[]>([]);
  useEffect(() => {
    api.gameCatalog().then(setCat, (e) => setError((e as Error).message));
    // Thunderstore's list is a bonus: when it can't be reached, Nexus Mods' still shows.
    api.tsGames().then(setTs, () => {});
  }, []);
  const have = new Set(games.map((g) => g.domain));
  const ready = useMemo(
    () => (cat ? cat.games.filter((g) => !have.has(g.domain)).map((g) => ({ g, steam: steamMatch(g.name, cat.installed) })).filter((x) => x.steam) : []),
    [cat, games], // eslint-disable-line react-hooks/exhaustive-deps
  );
  const found = useMemo(() => {
    if (!cat || q.trim().length < 2) return [];
    const n = norm(q);
    return cat.games
      .filter((g) => norm(g.name).includes(n) || g.domain.includes(n))
      .sort((a, b) => b.mods - a.mods)
      .slice(0, 40);
  }, [cat, q]);
  const tsHere = useMemo(() => (cat ? tsReady(ts, cat, games, ready.map((x) => x.g.name)) : []), [ts, cat, games, ready]);
  // Thunderstore games matching the search that the Nexus Mods results don't already show.
  const tsFound = useMemo(() => {
    if (q.trim().length < 2) return [];
    const n = norm(q);
    const shown = new Set(found.map((g) => norm(g.name)));
    return ts.filter((t) => (norm(t.name).includes(n) || t.label.includes(n)) && !shown.has(norm(t.name))).slice(0, 30);
  }, [ts, q, found]);

  const addTs = async (t: TsListed, steam?: { appId: number; path: string }) => {
    const domain = tsDomain(t, cat?.games ?? []);
    setBusy(domain);
    try {
      await api.addGame(domain, t.name, steam?.path ?? "", null, "", steam?.appId ?? t.steam ?? null);
      toast(`Added ${t.name}. Its mods are under Browse › Thunderstore${steam ? "" : ". Set its install folder on its card"}`);
      onAdded();
    } catch (e) {
      toast((e as Error).message);
    } finally {
      setBusy("");
    }
  };

  const tsRow = (t: TsListed, steam?: { appId: number; path: string }) => {
    const domain = tsDomain(t, cat?.games ?? []);
    const added = have.has(domain) || games.some((g) => t.steam != null && g.steamAppId === t.steam);
    return (
      <div key={`ts-${t.label}`} className="pick-item" style={{ cursor: "default" }}>
        <div className="grow" style={{ minWidth: 0 }}>
          <div className="row gap-sm wrap">
            <b className="ellipsis">{t.name}</b>
            <span className="pill accent">Thunderstore</span>
            {steam && <span className="pill ok">Installed in Steam</span>}
            {added && <span className="pill">Already added</span>}
          </div>
          <div className="meta">
            {t.supported ? "Mods on Thunderstore, no account needed" : "Mods on Thunderstore to look at (this game's mod loader can't be put in yet)"}
            {steam ? ` · ${steam.path}` : ""}
          </div>
        </div>
        {!added && (
          <button className="btn sm primary" disabled={!!busy} onClick={() => void addTs(t, steam)}>
            <Plus size={13} /> {busy === domain ? "Adding…" : "Add"}
          </button>
        )}
      </div>
    );
  };

  const add = async (g: { domain: string; name: string }, steam?: { appId: number; path: string }) => {
    setBusy(g.domain);
    try {
      await api.addGame(g.domain, g.name, steam?.path ?? "", null, "", steam?.appId ?? null);
      toast(`Added ${g.name}${steam ? "" : ". Set its install folder on its card"}`);
      onAdded();
    } catch (e) {
      toast((e as Error).message);
    } finally {
      setBusy("");
    }
  };

  const row = (g: { domain: string; name: string; mods: number }, steam?: { appId: number; path: string }) => (
    <div key={g.domain} className="pick-item" style={{ cursor: "default" }}>
      <div className="grow" style={{ minWidth: 0 }}>
        <div className="row gap-sm wrap">
          <b className="ellipsis">{g.name}</b>
          {steam && <span className="pill ok">Installed in Steam</span>}
          {have.has(g.domain) && <span className="pill">Already added</span>}
        </div>
        <div className="meta num">
          {g.mods.toLocaleString()} mods on Nexus Mods{steam ? ` · ${steam.path}` : ""}
        </div>
      </div>
      {!have.has(g.domain) && (
        <button className="btn sm primary" disabled={!!busy} onClick={() => void add(g, steam)}>
          <Plus size={13} /> {busy === g.domain ? "Adding…" : "Add"}
        </button>
      )}
    </div>
  );

  return (
    <Dialog
      wide
      title="Add a game"
      onClose={onClose}
      foot={
        <>
          <button className="btn left" onClick={onManual} title="Type its Nexus Mods name, folder and start command yourself">
            Another game…
          </button>
          <button className="btn" onClick={onClose}>
            Done
          </button>
        </>
      }
    >
      {error && <p className="err-text">{error}</p>}
      {!cat && !error && <p className="muted">Looking at Steam and Nexus Mods…</p>}
      {cat && (
        <>
          <h3 className="row gap-sm" style={{ marginTop: 0 }}>
            <Gamepad2 size={15} /> Ready to add from Steam
          </h3>
          {ready.length || tsHere.length ? (
            <div className="pick-list">
              {ready.map((x) => row(x.g, x.steam))}
              {tsHere.map((x) => tsRow(x.t, x.steam))}
            </div>
          ) : (
            <p className="muted small">Every Nexus Mods and Thunderstore game Steam has installed here is on your list already.</p>
          )}
          <h3 className="row gap-sm">
            <Search size={15} /> Every game on Nexus Mods and Thunderstore
          </h3>
          {!cat.games.length && <p className="muted small">Add your Nexus Mods API key in Settings to search Nexus Mods' games too. Thunderstore's need no account.</p>}
          <label className="search" style={{ display: "flex", marginBottom: 10 }}>
            <Search size={14} />
            <input autoFocus placeholder={`Search ${(cat.games.length + ts.length).toLocaleString()} games`} value={q} onChange={(e) => setQ(e.target.value)} style={{ width: "100%" }} aria-label="Search games on Nexus Mods and Thunderstore" />
          </label>
          {q.trim().length >= 2 &&
            (found.length || tsFound.length ? (
              <div className="pick-list">
                {found.map((g) => row(g, steamMatch(g.name, cat.installed)))}
                {tsFound.map((t) => tsRow(t, cat.installed.find((a) => (t.steam != null && a.appId === t.steam) || norm(a.name) === norm(t.name))))}
              </div>
            ) : (
              <p className="muted small">No game on Nexus Mods or Thunderstore matches “{q}”.</p>
            ))}
        </>
      )}
    </Dialog>
  );
}
