import { SavesGate, requestPlay } from "./SavesGate";
import { applyUi, deckOn } from "./deck";
import { setGameRunning, setPadActions, startPad } from "./pad";
import { PadHints } from "./PadHints";
import { DeckSetup } from "./DeckSetup";
import { UpdateBanner } from "./UpdateBanner";
import { Palette } from "./Palette";
import { showProblems, wantProfile, wantSetting } from "./nav";
import { ToolOutput } from "./pages/GameTools";
import { Guide } from "./pages/Guide";
import { PhoneSend } from "./PhoneSend";
import { GonePrompt } from "./pages/GoneGames";
import { useCallback, useEffect, useRef, useState } from "react";
import { Bell, Compass, Download, FolderOpen, Gamepad2, Layers, LifeBuoy, Settings as Cog } from "lucide-react";
import { api, type Profile, fileUrl, isDesktop, on, type DriveUse, type Game, type GameState, type Job, type Overview } from "./api";
import { GameStatus, QuickPlay, showing } from "./GameStatus";
import { GamePicker } from "./GamePicker";
import { Setup } from "./Setup";
import { Requests } from "./Requests";
import { pendingUpdates, profileProgress, takeUpdate } from "./progress";
import { ContextMenu, DiskBar, SpaceBar, Toast, Wordmark, type MenuEntry, type MenuState, type ToastMsg } from "./ui";
import { bytes, eta, speed } from "./format";
import { Downloads } from "./pages/Downloads";
import { Library } from "./pages/Library";
import { Games } from "./pages/Games";
import { SettingsPage } from "./pages/Settings";
import { AddDialog } from "./pages/AddDialog";
import { Browse } from "./pages/Browse";
import { Profiles } from "./pages/Profiles";
import { Activity } from "./pages/Activity";

export type Page = "downloads" | "library" | "browse" | "profiles" | "games" | "activity" | "guide" | "settings";

export interface Ctx {
  overview: Overview;
  setOverview: (o: Overview) => void;
  jobs: Job[];
  /** The list has been read once (so an empty list really is empty). */
  loaded: boolean;
  toast: (text: string, action?: ToastMsg["action"]) => void;
  /** Open a page, optionally picking a game too. */
  go: (p: Page, game?: string) => void;
  /** The game picked in the sidebar; null shows every game. */
  game: string | null;
  setGame: (g: string | null) => void;
  /** The games on this computer (Steam's and the ones added by hand). */
  games: Game[];
  reloadGames: () => void;
  openAdd: (address?: string) => void;
  libraryVersion: number;
  /** Show a right-click menu for something on the page. */
  menu: (e: React.MouseEvent, items: MenuEntry[]) => void;
  /** Walking through files that wait for a Mod manager download click, one page at a time. */
  guiding: boolean;
  guide: (on: boolean) => void;
  /** Where each game is after Play (starting, running, …), by game. */
  gameStates: Record<string, GameState>;
}

/** A free account's file that hasn't had its website click yet. */
export const awaitingClick = (j: Job) => j.status === "needsLink" && !j.hasLink;

const PAGES: { id: Page; label: string; icon: typeof Download }[] = [
  { id: "downloads", label: "Downloads", icon: Download },
  { id: "library", label: "Library", icon: FolderOpen },
  { id: "browse", label: "Browse", icon: Compass },
  { id: "profiles", label: "Profiles", icon: Layers },
  { id: "games", label: "Games", icon: Gamepad2 },
  { id: "activity", label: "Activity", icon: Bell },
  { id: "guide", label: "Help", icon: LifeBuoy },
  { id: "settings", label: "Settings", icon: Cog },
];

/** Put a finished download into its game's "new downloads" profile, with what it needs. */
/** Gives the profiles whose last waited-for update just went in (checked again already). */
async function intoProfile(j: Job): Promise<Profile[]> {
  const ps = await api.profiles().catch(() => []);
  const finished: Profile[] = [];
  // Profiles waiting for this file as an update: it takes the old file's place.
  const waiting = pendingUpdates();
  for (const p of ps) {
    if (!(waiting[p.id] ?? []).some((u) => u.modId === j.modId && u.fileId === j.fileId)) continue;
    await api.saveProfile({ ...p, mods: p.mods.map((m) => (m.modId === j.modId ? { ...m, fileId: j.fileId } : m)) }).catch(() => {});
    takeUpdate(p.id, j.modId, j.fileId);
    if (!pendingUpdates()[p.id]) {
      // The fix is in: check the profile again, so Activity and the profile show what's left.
      await api.checkProfile(p.id).catch(() => null);
      finished.push(p);
    }
  }
  const p = ps.find((x) => x.game === j.game && x.newDownloads);
  if (!p || p.mods.some((m) => m.modId === j.modId && m.fileId === j.fileId)) return finished;
  // A newer file of a mod already there replaces the old one, in its place.
  const at = p.mods.findIndex((m) => m.modId === j.modId);
  const mods = [...p.mods];
  if (at >= 0) mods[at] = { ...mods[at], fileId: j.fileId };
  else mods.push({ modId: j.modId, fileId: j.fileId, enabled: true });
  await api.saveProfile({ ...p, mods }).catch(() => {});
  await api.resolveProfile(p.id).catch(() => {});
  return finished;
}

function stored<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v == null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}
function store(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* no storage */
  }
}

function lastPage(): Page {
  try {
    const p = localStorage.getItem("zoms-modzilla:page");
    if (p && PAGES.some((x) => x.id === p)) return p as Page;
  } catch {
    /* no storage */
  }
  return "downloads";
}

export default function App({ first }: { first: Overview }) {
  const [overview, setOverview] = useState(first);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [page, setPage] = useState<Page>(first.hasKey ? lastPage() : "settings");
  const [toastMsg, setToast] = useState<ToastMsg | null>(null);
  const [adding, setAdding] = useState<string | false>(false);
  const [game, setGameState] = useState<string | null>(() => stored<string | null>("zoms-modzilla:game", null));
  const [recent, setRecent] = useState<string[]>(() => stored<string[]>("zoms-modzilla:recent-games", []));
  const [games, setGames] = useState<Game[]>([]);
  const [libraryVersion, setLibraryVersion] = useState(0);
  // While the account hasn't been checked yet, look every few seconds for the answer (reading
  // the app's state, not asking Nexus Mods), in case its announcement came before the page
  // was listening.
  const waitingForUser = overview.hasKey && !overview.user;
  useEffect(() => {
    if (!waitingForUser) return;
    const t = setInterval(() => void api.overview().then(setOverview, () => {}), 3000);
    return () => clearInterval(t);
  }, [waitingForUser]);
  // Where each game is after Play.
  const [gameStates, setGameStates] = useState<Record<string, GameState>>({});
  // The controller belongs to the game while one is starting or running.
  useEffect(() => {
    setGameRunning(Object.values(gameStates).some((s) => ["starting", "running"].includes(s.state)));
  }, [gameStates]);
  useEffect(() => {
    void api.gameStates().then((all) => setGameStates(Object.fromEntries(all.map((x) => [x.game, x]))), () => {});
    const off = on<GameState>("game:state", (x) => setGameStates((all) => ({ ...all, [x.game]: x })));
    return () => void off.then((f) => f());
  }, []);
  // Unread entries on the Activity page.
  const [unread, setUnread] = useState(0);
  useEffect(() => {
    void api.activity().then((a) => setUnread(a.filter((e) => !e.read).length), () => {});
    const off = on<number>("activity:changed", setUnread);
    return () => void off.then((f) => f());
  }, []);
  const [guiding, setGuiding] = useState(false);
  const finished = useRef(new Set<string>());
  const [menuState, setMenu] = useState<MenuState | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
  const menu = useCallback((e: React.MouseEvent, items: MenuEntry[]) => {
    e.preventDefault();
    e.stopPropagation();
    if (items.length) setMenu({ x: e.clientX, y: e.clientY, items });
  }, []);
  // Right-click does nothing, except where the page offers its own menu, in text boxes and on
  // selected text (where copy and paste are useful).
  useEffect(() => {
    const ctx = (e: MouseEvent) => {
      const t = e.target as HTMLElement;
      if (t.closest("input, textarea, [contenteditable]") || (window.getSelection()?.toString() ?? "").trim()) return;
      e.preventDefault();
    };
    window.addEventListener("contextmenu", ctx);
    return () => window.removeEventListener("contextmenu", ctx);
  }, []);
  const guidingRef = useRef(false);
  // Open the next waiting file's page on Nexus Mods (the person clicks Mod manager download
  // there). Stops when none are left.
  const openNext = useCallback(async (after?: string) => {
    const all = await api.queue();
    const next = all.find((j) => awaitingClick(j) && j.id !== after);
    if (!next) {
      guidingRef.current = false;
      setGuiding(false);
      void api.closeNexusWindow();
      return false;
    }
    // One window that moves from file to file (in the app), instead of a browser tab each.
    await api.nexusWindow(fileUrl(next.game, next.modId, next.fileId)).catch(() => {});
    return true;
  }, []);
  const guide = useCallback(
    (start: boolean) => {
      guidingRef.current = start;
      setGuiding(start);
      if (start) void openNext();
    },
    [openNext],
  );

  const toast = useCallback((text: string, action?: ToastMsg["action"]) => setToast({ id: Date.now(), text, action }), []);
  const setGame = useCallback((g: string | null) => {
    setGameState(g);
    store("zoms-modzilla:game", g);
    if (g)
      setRecent((r) => {
        const next = [g, ...r.filter((x) => x !== g)].slice(0, 20);
        store("zoms-modzilla:recent-games", next);
        return next;
      });
  }, []);
  const reloadGames = useCallback(() => void api.games().then(setGames, () => {}), []);
  // One game is always picked: the last one, or the most recent one still here, or the first.
  useEffect(() => {
    if (!games.length || games.some((g) => g.domain === game)) return;
    const next = recent.find((d) => games.some((g) => g.domain === d)) ?? [...games].sort((a, b) => a.name.localeCompare(b.name))[0].domain;
    setGame(next);
  }, [games]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(reloadGames, [reloadGames]);
  // Coming back to the window (from Steam, say): read the games again, in case a setting there
  // changed. Only reads this computer.
  useEffect(() => {
    const back = () => reloadGames();
    window.addEventListener("focus", back);
    return () => window.removeEventListener("focus", back);
  }, [reloadGames]);
  const go = useCallback((p: Page, g?: string) => {
    setPage(p);
    if (g !== undefined) setGame(g);
    try {
      localStorage.setItem("zoms-modzilla:page", p);
    } catch {
      /* no storage */
    }
  }, [setGame]);

  useEffect(() => {
    void api.queue().then((j) => {
      setJobs(j);
      setLoaded(true);
    });
    const offs = [
      on<Job>("queue:job", (j) => {
        // A file just finished: into the profile that takes new downloads for its game (once).
        if (j.status === "done" && !finished.current.has(j.id)) {
          finished.current.add(j.id);
          void intoProfile(j).then((done) => {
            for (const p of done)
              toast(`All the updates for “${p.name}” are in. Put the mods in the game and play to check they fixed it.`, {
                label: "Open",
                run: () => {
                  wantProfile(p.id);
                  go("profiles", p.game);
                },
              });
          });
        }
        setJobs((all) => (all.some((x) => x.id === j.id) ? all.map((x) => (x.id === j.id ? j : x)) : all));
      }),
      on<Job[]>("queue:all", setJobs),
      on<null>("library:changed", () => setLibraryVersion((v) => v + 1)),
      on<Job>("nxm:added", (j) => {
        void api.queue().then(setJobs);
        if (guidingRef.current)
          void openNext(j.id).then((more) => toast(more ? `Got the link for “${j.name}”. Opened the next file.` : `Got the link for “${j.name}”. That was the last one.`));
        else toast(`Added “${j.name}” to downloads`);
      }),
      on<string>("nxm:error", (e) => toast(e)),
      // Every answer from Nexus Mods says how many requests are left; show the latest.
      on<Overview["limits"]>("limits:changed", (limits) => setOverview((o) => ({ ...o, limits }))),
      on<null>("queue:idle", () => toast("All downloads finished")),
      on<null>("nexus:manual", () => toast("That was Manual download, which doesn't reach Zom's Modzilla. Click Slow download instead.")),
      on<null>("nexus:closed", () => {
        if (guidingRef.current) {
          guidingRef.current = false;
          setGuiding(false);
        }
      }),
      on<null>("account:changed", () => void api.overview().then(setOverview)),
      on<string>("remote:link", (link) => setAdding(link)),
      on<string>("collection:added", (name) => {
        toast(`Added the collection “${name}” to downloads, with a profile`);
        void api.queue().then(setJobs);
      }),
    ];
    return () => offs.forEach((p) => void p.then((off) => off()));
  }, [toast, openNext]);

  // Say when a profile (one made from a collection or a mod pack, say) has all its mods: the
  // conflict check has run by then, so it's ready to play.
  const complete = useRef<Set<string> | null>(null);
  useEffect(() => {
    // A download landed: put it into profiles of its game that were waiting for it as a
    // requirement (requirement answers are kept for a day, so this rarely asks Nexus Mods).
    if (libraryVersion > 0 && game)
      void api.profiles().then((ps) => ps.filter((p) => p.game === game && !p.manualRequirements).forEach((p) => void api.resolveProfile(p.id).catch(() => {})));
    void Promise.all([api.profiles(), api.library()]).then(([profiles, library]) => {
      const now = new Set(profiles.filter((p) => p.mods.length > 0 && profileProgress(p, library).have === profileProgress(p, library).total).map((p) => p.id));
      const before = complete.current;
      complete.current = now;
      if (!before) return;
      const done = profiles.filter((p) => now.has(p.id) && !before.has(p.id) && profileProgress(p, library).total > 1);
      if (done.length) toast(`“${done[0].name}” has all ${profileProgress(done[0], library).total} mods. It's ready to check and play.`, { label: "Open", run: () => go("profiles", done[0].game) });
    }, () => {});
  }, [libraryVersion]); // eslint-disable-line react-hooks/exhaustive-deps

  // Quick start: each game gets a "My mods" profile the first time it's picked, and finished
  // downloads go into it (or whichever profile is set to take new downloads).
  useEffect(() => {
    if (!game || !games.some((g) => g.domain === game)) return;
    const flag = `zoms-modzilla:made-default:${game}`;
    if (stored(flag, false)) return;
    void api.profiles().then(async (ps) => {
      store(flag, true);
      if (ps.some((p) => p.game === game)) return;
      await api.saveProfile({ id: "", name: "My mods", game, mods: [], newDownloads: true }).catch(() => {});
    });
  }, [game, games]);

  // Ctrl+K finds anything; N adds a mod, unless you're typing.
  const [finding, setFinding] = useState(false);
  const [phone, setPhone] = useState(false);
  const online = useOnline();
  // Steam Deck mode and the controller: LB/RB change page, Y plays, Menu finds anything.
  const [deck, setDeck] = useState(false);
  useEffect(() => {
    const on = () => setDeck(deckOn());
    window.addEventListener("zoms:ui", on);
    void applyUi().then(on);
    startPad();
    return () => window.removeEventListener("zoms:ui", on);
  }, []);
  useEffect(() => {
    setPadActions({
      page: (delta) => {
        const i = PAGES.findIndex((x) => x.id === page);
        const next = PAGES[(i + delta + PAGES.length) % PAGES.length];
        go(next.id);
        setTimeout(() => document.querySelector<HTMLElement>(".nav-item.active")?.focus(), 50);
      },
      play: () => {
        const b = document.querySelector<HTMLButtonElement>(".hero .btn.primary, .quick-play");
        if (b && !b.disabled) b.click();
        else toast("Nothing to play here: pick a game with a profile first.");
      },
      find: () => setFinding(true),
    });
    return () => setPadActions(null);
  }, [page, go]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key === "k" || e.key === "K")) {
        e.preventDefault();
        setFinding((f) => !f);
        return;
      }
      // For Steam Input: the Deck's back buttons can be set to these keys.
      const fkey: Record<string, () => void> = { F1: () => go("guide"), F2: () => setFinding((f) => !f), F3: () => go("downloads"), F4: () => setPhone(true) };
      if (fkey[e.key] && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        fkey[e.key]();
        return;
      }
      const t = e.target as HTMLElement;
      if (typeof t?.closest !== "function" || t.closest("input, textarea, select, [contenteditable]") || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key === "n" || e.key === "N") {
        e.preventDefault();
        setAdding("");
      }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, []);

  const active = jobs.filter((j) => !["done", "paused"].includes(j.status)).length;
  const ctx: Ctx = { overview, setOverview, jobs, loaded, toast, go, game, setGame, games, reloadGames, openAdd: (a?: string) => setAdding(a ?? ""), libraryVersion, guiding, guide, menu, gameStates };
  const user = overview.user;
  const left = overview.limits;

  return (
    <div className="app">
      <nav className="sidebar" aria-label="Main">
        <Wordmark />
        <GamePicker
          games={games}
          game={game}
          recent={recent}
          onPick={setGame}
          onManage={() => go("games")}
          onProfile={(p) => {
            wantProfile(p.id);
            go("profiles", p.game);
          }}
        />
        <div className="nav-items">
        {PAGES.map(({ id, label, icon: Icon }) => (
          <button key={id} className={`nav-item${page === id ? " active" : ""}`} onClick={() => go(id)} title={label}>
            <Icon size={16} />
            <span className="label">{label}</span>
            {id === "downloads" && active > 0 && <span className="pill accent label">{active}</span>}
            {id === "activity" && unread > 0 && page !== "activity" && <span className="pill warn label">{unread}</span>}
          </button>
        ))}
        </div>
        <div className="nav-gap" />
        <div className="side-foot">
          <GameStatus
            states={Object.values(gameStates)}
            gameName={(d) => games.find((x) => x.domain === d)?.name ?? d}
            onOpen={(x) => go(x.profile ? "profiles" : "games", x.game)}
            onDismiss={(d) =>
              setGameStates((all) => {
                const next = { ...all };
                delete next[d];
                return next;
              })
            }
          />
          {!(game && gameStates[game] && showing(gameStates[game])) && (
            <QuickPlay
              game={games.find((g) => g.domain === game)}
              onPlay={(id, name) => {
                requestPlay(id, () => {
                  toast(`Putting “${name}” in and starting the game…`);
                  void api.play(id).then(() => reloadGames(), (e) => toast((e as Error).message));
                });
              }}
            />
          )}
          <DownloadStatus jobs={jobs} onOpen={() => go("downloads")} />
          {user ? (
            <>
              <span>
                Signed in as <b>{user.name}</b> {user.isPremium ? <span className="pill accent">Premium</span> : <span className="pill">Free</span>}
              </span>
              <Requests limits={left} />
              <Drives overview={overview} game={games.find((g) => g.domain === game)} libraryVersion={libraryVersion} />
            </>
          ) : overview.hasKey ? (
            <span>Checking your account…</span>
          ) : (
            <span>Add your API key in Settings to start.</span>
          )}
        </div>
      </nav>
      {deck && <PadHints />}
      <DeckSetup games={games} hasKey={overview.hasKey} toast={toast} goSettings={() => (wantSetting({ setting: "nexus" }), go("settings"))} reloadGames={reloadGames} />
      <main className="main">
        <UpdateBanner />
        {!online && (
          <div className="banner warn">
            <b>You're offline.</b> Your library, profiles and Play still work. Browse, update checks and downloads wait for the connection.
          </div>
        )}
        {!isDesktop && (
          <div className="banner demo-banner">
            <b>Live demo.</b> Try anything. Changes are only kept in this browser tab, and downloads are pretend.{" "}
            {!new URLSearchParams(location.search).has("free") ? <a href="?free">Try it as a free account</a> : <a href="?">Try it as Premium</a>}
            {" · "}
            <a
              href="?"
              onClick={(e) => {
                e.preventDefault();
                // Everything back to the start: the made-up data reloads, and what this browser
                // remembers (picked game, recent games, page, theme) is forgotten.
                try {
                  Object.keys(localStorage)
                    .filter((k) => k.startsWith("zoms-modzilla:"))
                    .forEach((k) => localStorage.removeItem(k));
                } catch {
                  /* no storage */
                }
                location.href = location.pathname + location.search;
              }}
            >
              Reset demo
            </a>
          </div>
        )}
        {page !== "settings" && <Setup {...ctx} />}
        {page === "downloads" && <Downloads {...ctx} />}
        {page === "library" && <Library {...ctx} />}
        {page === "browse" && <Browse {...ctx} />}
        {page === "profiles" && <Profiles {...ctx} />}
        {page === "games" && <Games {...ctx} />}
        {page === "activity" && <Activity {...ctx} />}
        {page === "guide" && <Guide {...ctx} />}
        {page === "settings" && <SettingsPage {...ctx} />}
      </main>
      {adding !== false && <AddDialog {...ctx} initial={adding} onClose={() => setAdding(false)} />}
      <ContextMenu menu={menuState} onClose={closeMenu} />
      <Toast toast={toastMsg} onDone={() => setToast(null)} />
      <GonePrompt toast={toast} />
      <SavesGate
        games={games}
        toast={toast}
        jobs={jobs}
        onShow={(p) => {
          wantProfile(p.id);
          showProblems(p.id);
          go("profiles", p.game);
          // Its check, once the page has it.
          let tries = 0;
          const look = () => {
            const panel = document.querySelector<HTMLElement>(".check-panel");
            if (!panel) return void (tries++ < 20 && setTimeout(look, 150));
            panel.scrollIntoView({ behavior: "smooth", block: "start" });
            panel.querySelector<HTMLElement>("[data-show-problems]")?.focus({ preventScroll: true });
          };
          setTimeout(look, 150);
        }}
      />
      <ToolOutput toast={toast} />
      {phone && <PhoneSend onClose={() => setPhone(false)} />}
      {finding && <Palette games={games} go={go} setGame={setGame} openAdd={() => setAdding("")} onClose={() => setFinding(false)} />}
    </div>
  );
}

/** Whether the computer has a connection (the browser engine's own idea of it). */
function useOnline() {
  const [online, setOnline] = useState(typeof navigator === "undefined" ? true : navigator.onLine);
  useEffect(() => {
    const up = () => setOnline(true);
    const down = () => setOnline(false);
    window.addEventListener("online", up);
    window.addEventListener("offline", down);
    return () => {
      window.removeEventListener("online", up);
      window.removeEventListener("offline", down);
    };
  }, []);
  return online;
}

/** The corner summary of the download list: what's going, how fast, and what's left. */
function DownloadStatus({ jobs, onOpen }: { jobs: Job[]; onOpen: () => void }) {
  const active = jobs.filter((j) => ["starting", "downloading", "storing"].includes(j.status));
  const queued = jobs.filter((j) => ["queued", "waiting"].includes(j.status)).length;
  const clicks = jobs.filter(awaitingClick).length;
  const paused = jobs.filter((j) => j.status === "paused").length;
  const done = jobs.filter((j) => j.status === "done").length;
  if (!active.length && !queued && !clicks && !paused) return null;
  const rate = active.reduce((n, j) => n + j.speed, 0);
  const total = jobs.filter((j) => j.status !== "failed").length;
  const now = active[0];
  // Overall, by size (files whose size isn't known yet count once they are).
  const counted = jobs.filter((j) => j.status !== "failed");
  const allBytes = counted.reduce((n, j) => n + j.size, 0);
  const gotBytes = counted.reduce((n, j) => n + (j.status === "done" ? j.size : Math.min(j.received, j.size)), 0);
  const parts = [queued ? `${queued} waiting` : "", clicks ? `${clicks} need your click` : "", paused ? `${paused} paused` : ""].filter(Boolean);
  return (
    <button className="dl-status" onClick={onOpen} title="Open Downloads">
      <span className="row between">
        <b>{active.length ? (active.length > 1 ? `Downloading ${active.length}` : now.status === "storing" ? "Storing" : "Downloading") : paused && !queued ? "Paused" : "Waiting"}</b>
        {rate > 0 && <span className="num muted">{speed(rate)}</span>}
      </span>
      {now && (
        <>
          <span className="ellipsis" title={now.modName}>
            {now.modName}
          </span>
          <span className="disk-bar" aria-hidden="true">
            <span style={{ width: `${now.size ? Math.min(100, (now.received / now.size) * 100) : 0}%` }} />
          </span>
          <span className="num muted">
            {now.status === "storing" ? "Moving into the library" : now.size ? `${bytes(now.received)} of ${bytes(now.size)}${now.speed ? ` · ${eta(now.size - now.received, now.speed)} left` : ""}` : "Starting"}
          </span>
        </>
      )}
      <span className="row between dl-total-head">
        <span className="muted">All files</span>
        {allBytes > 0 && <span className="num muted">{Math.floor((gotBytes / allBytes) * 100)}%</span>}
      </span>
      <span className="disk-bar total" aria-hidden="true">
        <span style={{ width: `${allBytes ? (gotBytes / allBytes) * 100 : total ? (done / total) * 100 : 0}%` }} />
      </span>
      <span className="num muted">
        {done} of {total} done{allBytes ? <> · <span className="nb">{bytes(gotBytes)}</span> of <span className="nb">{bytes(allBytes)}</span></> : ""}
        {parts.length ? ` · ${parts.join(" · ")}` : ""}
      </span>
    </button>
  );
}

/** Free space where it matters for the picked game: the library's drive, and the game's own
 * drive when it's a different one (mods are copied there instead of linked). */
function Drives({ overview, game, libraryVersion }: { overview: Overview; game?: Game; libraryVersion: number }) {
  // What fills each drive: measured by the app (it walks the library at most every two minutes).
  // Read again every minute and when the window comes back, so space freed elsewhere (a game
  // uninstalled in Steam, files deleted) shows up without restarting.
  const [drives, setDrives] = useState<DriveUse[] | null>(null);
  const domain = game?.domain;
  useEffect(() => {
    let live = true;
    const read = () => void api.diskUsage(domain).then((d) => live && setDrives(d), () => live && setDrives(null));
    const t = setTimeout(read, 600);
    const every = setInterval(read, 60_000);
    window.addEventListener("focus", read);
    return () => {
      live = false;
      clearTimeout(t);
      clearInterval(every);
      window.removeEventListener("focus", read);
    };
  }, [domain, libraryVersion]);
  if (drives?.length) return <>{drives.map((d) => <SpaceBar key={d.holds.join()} d={d} />)}</>;
  const lib = { free: overview.freeSpace, total: overview.totalSpace };
  return <DiskBar free={lib.free} total={lib.total} label="mods" />;
}
