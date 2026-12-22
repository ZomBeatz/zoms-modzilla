// GameBanana, mod.io and CurseForge, for one game. The store's game is matched to yours by name
// the first time (and can be changed); Get shows a mod's files and downloads the one you pick
// into the library, and into a profile when one is picked. mod.io needs a key of your own
// (Settings › Accounts) and its terms ask that mod.io's branding shows wherever its API is used,
// so every list and file picker names and links the store. CurseForge works only in builds
// with Zom's Modzilla's own approved key; GameBanana needs nothing.

import { useEffect, useRef, useState } from "react";
import { Download, ExternalLink, Heart, KeyRound, Package, Search } from "lucide-react";
import { api, openUrl, type Profile, type StoreFile, type StoreGame, type StoreId, type StoreInfo, type StoreMod } from "../api";
import { wantSetting } from "../nav";
import type { Page } from "../App";
import { Dialog } from "../ui";
import { bytes, plural, when } from "../format";

const count = (n: number) => (n >= 1_000_000 ? `${(n / 1_000_000).toFixed(1)}M` : n >= 1000 ? `${(n / 1000).toFixed(n >= 10000 ? 0 : 1)}k` : String(n));
const SORTS: [string, string][] = [
  ["popular", "Popular"],
  ["rating", "Top rated"],
  ["new", "Just updated"],
];
const LABELS: Record<StoreId, string> = { gamebanana: "GameBanana", modio: "mod.io", curseforge: "CurseForge" };
const HOMES: Record<StoreId, string> = { gamebanana: "https://gamebanana.com", modio: "https://mod.io", curseforge: "https://www.curseforge.com" };

/** What a store asks for before it shows anything, in a sentence. */
export function keyHelp(store: StoreId): string {
  return store === "modio"
    ? "mod.io needs a key of your own: sign in at mod.io, open API Access and make a read-only key, then paste it in Settings › Accounts. mod.io approves keys, which can take a little while."
    : store === "curseforge"
      ? "CurseForge isn't in this build of Zom's Modzilla yet: it needs Zom's Modzilla's own key, which CurseForge approves."
      : "";
}

/** The store's name, linked to its site: whatever shows here came from it. */
export function StoreCredit({ store, toast }: { store: StoreId; toast: (t: string) => void }) {
  return (
    <a
      className="store-credit accent-link"
      href={HOMES[store]}
      onClick={(e) => {
        e.preventDefault();
        void openUrl(HOMES[store]).catch((err) => toast((err as Error).message));
      }}
    >
      {LABELS[store]}
    </a>
  );
}

export function StoreBrowse({ store, game, gameName, adult, toast, go, onProfile }: { store: StoreId; game: string; gameName: string; adult: "show" | "blur" | "hide"; toast: (t: string) => void; go: (p: Page, game?: string) => void; onProfile: (p: Profile) => void }) {
  const label = LABELS[store];
  const [info, setInfo] = useState<StoreInfo | null>(null);
  // undefined: still looking; null: no match yet, so ask which game it is.
  const [sg, setSg] = useState<StoreGame | null | undefined>(undefined);
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    api.stores().then(
      (all) => {
        if (!live) return;
        const me = all.find((s) => s.id === store) ?? null;
        setInfo(me);
        if (me && (me.available === false || (me.needsKey && !me.hasKey))) return;
        api.storeGame(store, game).then(
          (g) => live && setSg(g),
          (e) => {
            if (!live) return;
            setError((e as Error).message);
            setSg(null);
          },
        );
      },
      (e) => live && setError((e as Error).message),
    );
    return () => {
      live = false;
    };
  }, [store, game]);

  if (info && info.available === false) {
    return (
      <div className="empty">
        <KeyRound size={32} />
        <p>{keyHelp(store)}</p>
      </div>
    );
  }
  if (info && info.needsKey && !info.hasKey) {
    return (
      <div className="empty">
        <KeyRound size={32} />
        <p>{keyHelp(store)}</p>
        <div className="row gap-sm wrap">
          <button className="btn primary" onClick={() => (wantSetting({ setting: "modio" }), go("settings"))}>
            Go to Settings
          </button>
          {info.keyPage && (
            <button className="btn" onClick={() => void openUrl(info.keyPage!).catch((e) => toast((e as Error).message))}>
              <ExternalLink size={15} /> Get a key from {label}
            </button>
          )}
        </div>
      </div>
    );
  }
  if (sg === undefined) return <p className="muted">{error ? <span className="err-text">{error}</span> : `Looking for ${gameName} on ${label}…`}</p>;
  if (sg === null) return <GamePick store={store} game={game} gameName={gameName} error={error} toast={toast} onPick={(g) => setSg(g)} />;
  return <StoreMods store={store} game={game} sg={sg} adult={adult} toast={toast} onProfile={onProfile} onChange={() => setSg(null)} />;
}

/** "Which game on GameBanana is this?": a search over the store's games. */
function GamePick({ store, game, gameName, error, toast, onPick }: { store: StoreId; game: string; gameName: string; error: string; toast: (t: string) => void; onPick: (g: StoreGame) => void }) {
  const label = LABELS[store];
  const [q, setQ] = useState(gameName);
  const [found, setFound] = useState<StoreGame[] | null>(null);
  const [err, setErr] = useState(error);
  useEffect(() => {
    if (q.trim().length < 2) return setFound([]);
    let live = true;
    const t = setTimeout(() => {
      setFound(null);
      api.storeFindGames(store, q).then(
        (g) => live && (setFound(g), setErr("")),
        (e) => live && (setErr((e as Error).message), setFound([])),
      );
    }, 300);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [store, q]);
  const pick = async (g: StoreGame) => {
    try {
      await api.storeLink(store, game, g);
      onPick(g);
    } catch (e) {
      toast((e as Error).message);
    }
  };
  return (
    <div className="panel" style={{ padding: 16 }}>
      <h2 className="h3" style={{ marginTop: 0 }}>
        Which game on {label} is {gameName}?
      </h2>
      <p className="muted small">{label} names games its own way, so pick it once and Zom's Modzilla remembers.</p>
      <label className="pal-search small-search" style={{ display: "flex", marginBottom: 10 }}>
        <Search size={14} />
        <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={`Search ${label}'s games`} aria-label={`Search ${label}'s games`} style={{ width: "100%" }} />
      </label>
      {err && <p className="err-text">{err}</p>}
      {found === null ? (
        <p className="muted small">Looking…</p>
      ) : found.length === 0 ? (
        q.trim().length >= 2 && !err && <p className="muted small">No game on {label} matches “{q}”. It may not have mods there.</p>
      ) : (
        <div className="pick-list">
          {found.map((g) => (
            <div key={g.id} className="pick-item" style={{ cursor: "default" }}>
              <b className="grow ellipsis">{g.name}</b>
              <button className="btn sm primary" onClick={() => void pick(g)}>
                This one
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

function StoreMods({ store, game, sg, adult, toast, onProfile, onChange }: { store: StoreId; game: string; sg: StoreGame; adult: "show" | "blur" | "hide"; toast: (t: string) => void; onProfile: (p: Profile) => void; onChange: () => void }) {
  const label = LABELS[store];
  const [typed, setTyped] = useState("");
  const [q, setQ] = useState("");
  const [sort, setSort] = useState("popular");
  const [found, setFound] = useState<{ results: StoreMod[]; total: number } | null>(null);
  const [more, setMore] = useState(0);
  const [error, setError] = useState("");
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [into, setInto] = useState("");
  const [open, setOpen] = useState<StoreMod | null>(null);

  useEffect(() => {
    const t = setTimeout(() => setQ(typed), 350);
    return () => clearTimeout(t);
  }, [typed]);
  useEffect(() => {
    api.profiles().then((ps) => setProfiles(ps.filter((p) => p.game === game)), () => {});
  }, [game]);
  useEffect(() => setMore(0), [store, game, q, sort]);
  // Each search knows what it was for: an answer to an older one is dropped.
  const asked = useRef("");
  useEffect(() => {
    const key = `${store}\n${game}\n${sg.id}\n${q}\n${sort}`;
    const first = asked.current !== key;
    asked.current = key;
    const offset = first ? 0 : more;
    setError("");
    if (!offset) setFound(null);
    api.storeSearch(store, game, q, sort, offset).then(
      (r) => {
        if (asked.current !== key) return;
        setFound((f) => (offset && f ? { results: [...f.results, ...r.results.filter((m) => !f.results.some((x) => x.id === m.id))], total: r.total } : r));
      },
      (e) => {
        if (asked.current !== key) return;
        setError((e as Error).message);
        setFound((f) => f ?? { results: [], total: 0 });
      },
    );
  }, [store, game, sg.id, q, sort, more]);

  const unlink = async () => {
    try {
      await api.storeLink(store, game, null);
      onChange();
    } catch (e) {
      toast((e as Error).message);
    }
  };
  const visit = (m: StoreMod) => m.url && void openUrl(m.url).catch((e) => toast((e as Error).message));

  return (
    <>
      <p className="muted small row gap-sm wrap">
        <span>
          Mods from <StoreCredit store={store} toast={toast} /> for <b>{sg.name}</b>.
        </span>
        <button className="link-name accent-link small" onClick={() => void unlink()}>
          Not this game?
        </button>
      </p>
      <div className="toolbar">
        <label className="pal-search small-search grow">
          <Search size={14} />
          <input placeholder={`Search ${label}'s mods for this game`} value={typed} onChange={(e) => setTyped(e.target.value)} aria-label={`Search ${label}'s mods`} />
        </label>
        <div className="seg">
          {SORTS.map(([id, l]) => (
            <button key={id} className={sort === id ? "active" : ""} onClick={() => setSort(id)}>
              {l}
            </button>
          ))}
        </div>
        <label className="row gap-sm small" title="Get also puts the mod into this profile">
          Put into
          <select value={into} onChange={(e) => setInto(e.target.value)}>
            <option value="">just the library</option>
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
        </label>
      </div>
      {error && <p className="err-text">{error}</p>}
      {found === null ? (
        <p className="muted">Asking {label}…</p>
      ) : found.results.length === 0 && !error ? (
        <div className="empty">
          <Package size={28} />
          <p>{q ? `Nothing on ${label} matches “${q}”.` : `${label} has no mods for ${sg.name} yet.`}</p>
        </div>
      ) : (
        <>
          <p className="muted small">
            {plural(found.total, "mod")}
            {q ? ` matching “${q}”` : ""} on {label}.
          </p>
          <div className="browse-grid">
            {found.results.map((m) => (
              <div key={m.id} className="panel browse-card">
                <button className="browse-pic" onClick={() => (m.blocked ? visit(m) : setOpen(m))} title={m.blocked ? `Open on ${label}` : "Pick a file to download"}>
                  {m.picture ? <img src={m.picture} alt="" loading="lazy" className={m.adult && adult !== "show" ? "blurred" : undefined} /> : <Package size={28} />}
                  {m.adult && <span className="pill warn browse-badge">Adult</span>}
                  {m.blocked && <span className="pill browse-badge">{label} only</span>}
                </button>
                <div className="browse-body">
                  <b className="ellipsis" title={m.name}>
                    {m.name}
                  </b>
                  <div className="meta">
                    {m.author && <span>by {m.author}</span>}
                    {m.updated > 0 && <span>{when(m.updated)}</span>}
                  </div>
                  {m.summary && <p className="browse-summary">{m.summary.replace(/<[^>]+>/g, "")}</p>}
                  <div className="row gap-sm">
                    {m.downloads > 0 && (
                      <span className="muted small num row gap-sm" title="Downloads">
                        <Download size={12} /> {count(m.downloads)}
                      </span>
                    )}
                    {m.likes > 0 && (
                      <span className="muted small num row gap-sm" title="Likes">
                        <Heart size={12} /> {count(m.likes)}
                      </span>
                    )}
                    <span className="grow" />
                    {m.url && (
                      <button className="icon-btn" title={`Open on ${label}`} aria-label={`Open on ${label}`} onClick={() => visit(m)}>
                        <ExternalLink size={14} />
                      </button>
                    )}
                    {m.blocked ? (
                      <button className="btn sm" onClick={() => visit(m)} title={`Its maker only allows downloads on ${label}'s own site or app`}>
                        On {label}
                      </button>
                    ) : (
                      <button className="btn sm primary" onClick={() => setOpen(m)}>
                        Get…
                      </button>
                    )}
                  </div>
                </div>
              </div>
            ))}
          </div>
          {found.results.length < found.total && (
            <button className="btn" style={{ marginTop: 12 }} onClick={() => setMore(found.results.length)}>
              Show more
            </button>
          )}
        </>
      )}
      {open && (
        <FilePick
          store={store}
          game={game}
          item={open}
          profile={profiles.find((p) => p.id === into) ?? null}
          toast={toast}
          onClose={() => setOpen(null)}
          onDone={(p) => {
            setOpen(null);
            if (p) onProfile(p);
          }}
        />
      )}
    </>
  );
}

/** A store mod's files, newest first, each with Get. */
function FilePick({ store, game, item, profile, toast, onClose, onDone }: { store: StoreId; game: string; item: StoreMod; profile: Profile | null; toast: (t: string) => void; onClose: () => void; onDone: (p: Profile | null) => void }) {
  const label = LABELS[store];
  const [files, setFiles] = useState<StoreFile[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState<number | null>(null);
  useEffect(() => {
    api.storeFiles(store, game, item.id).then(setFiles, (e) => {
      setError((e as Error).message);
      setFiles([]);
    });
  }, [store, game, item.id]);
  const get = async (f: StoreFile) => {
    setBusy(f.id);
    try {
      const r = await api.storeGet(store, game, item, f.id, profile?.id ?? null);
      toast(`${r.added ? `Downloaded ${item.name}` : `${item.name} is in your library already`}${r.profile ? ` · in “${r.profile.name}”` : ""}`);
      onDone(r.profile);
    } catch (e) {
      toast((e as Error).message);
    } finally {
      setBusy(null);
    }
  };
  return (
    <Dialog
      title={`${item.name} on ${label}`}
      onClose={onClose}
      foot={
        <>
          <span className="muted small grow">
            Files from <StoreCredit store={store} toast={toast} />
          </span>
          <button className="btn" onClick={onClose}>
            Close
          </button>
        </>
      }
    >
      {profile && <p className="muted small">Get also puts it into “{profile.name}”.</p>}
      {error && <p className="err-text">{error}</p>}
      {files === null ? (
        <p className="muted">Asking {label} for its files…</p>
      ) : files.length === 0 ? (
        !error && <p className="muted">This mod has no files to download.</p>
      ) : (
        <div className="pick-list">
          {files.map((f, i) => (
            <div key={f.id} className="pick-item" style={{ cursor: "default" }}>
              <div className="grow" style={{ minWidth: 0 }}>
                <div className="row gap-sm wrap">
                  <b className="ellipsis">{f.name}</b>
                  {f.version && <span className="pill">v{f.version}</span>}
                  {i === 0 && <span className="pill ok">Newest</span>}
                </div>
                <div className="meta num">
                  {[f.size > 0 ? bytes(f.size) : "", f.uploaded > 0 ? when(f.uploaded) : "", f.blocked ? `downloads only on ${label}'s own site or app` : ""].filter(Boolean).join(" · ")}
                </div>
                {f.description && f.description !== f.name && <p className="small muted ellipsis">{f.description.replace(/<[^>]+>/g, "")}</p>}
              </div>
              <button className="btn sm primary" disabled={busy !== null || f.blocked} onClick={() => void get(f)}>
                {busy === f.id ? "Getting…" : "Get"}
              </button>
            </div>
          ))}
        </div>
      )}
    </Dialog>
  );
}
