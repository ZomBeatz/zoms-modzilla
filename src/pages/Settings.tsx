// Settings: one section on screen at a time, picked from the list beside it, and a search that
// finds any setting by its name or by other words for it. What each setting is called, and where
// it is, comes from settingsindex.ts; the sections are in settings/.

import { useEffect, useRef, useState } from "react";
import { Bot, ChevronLeft, ChevronRight, Download, Gamepad2, HardDrive, Info, LifeBuoy, Palette, Search, SlidersHorizontal, UserRound, X } from "lucide-react";
import { api, isDesktop, type Settings } from "../api";
import type { Ctx } from "../App";
import { onWantSetting, peekWantedSetting } from "../nav";
import { findSettings, SECTIONS, sectionLabel, SETTINGS, type SectionId, type SettingId } from "../settingsindex";
import { useUpdate } from "../UpdateBanner";
import { AiSettings } from "./AiSettings";
import { AboutSection } from "./settings/About";
import { AccountsSection } from "./settings/Accounts";
import { DeckSection } from "./settings/Deck";
import { DownloadsSection } from "./settings/Downloads";
import { HelpSection } from "./settings/Help";
import { AppearanceSection, GeneralSection } from "./settings/Look";
import { StorageSection } from "./settings/Storage";

export interface SectionProps {
  ctx: Ctx;
  /** Save some settings; false when it didn't work (the reason is shown). */
  save: (patch: Partial<Settings>) => Promise<boolean>;
}

const ICONS: Record<SectionId, typeof Info> = { accounts: UserRound, downloads: Download, storage: HardDrive, appearance: Palette, general: SlidersHorizontal, deck: Gamepad2, ai: Bot, help: LifeBuoy, about: Info };

/** The section open last, until the app closes. */
let lastSection: SectionId = "accounts";

/** Too narrow for the list and a section side by side: one or the other (like a phone's settings). */
function useNarrow() {
  const ref = useRef<HTMLDivElement>(null);
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const look = () => setNarrow(el.clientWidth < 660);
    look();
    const o = new ResizeObserver(look);
    o.observe(el);
    return () => o.disconnect();
  }, []);
  return [ref, narrow] as const;
}

export function SettingsPage(ctx: Ctx) {
  const { overview, setOverview, toast } = ctx;
  const wanted = peekWantedSetting();
  const [section, setSection] = useState<SectionId>(() => (overview.hasKey ? lastSection : "accounts"));
  // On a narrow page: a section is open (else the list of them is).
  const [inside, setInside] = useState(!!wanted || !overview.hasKey);
  const [q, setQ] = useState("");
  const [target, setTarget] = useState<{ id: SettingId } | null>(null);
  const [ref, narrow] = useNarrow();
  const search = useRef<HTMLInputElement>(null);
  const update = useUpdate();

  const open = (id: SectionId) => {
    lastSection = id;
    setSection(id);
    setInside(true);
    setQ("");
    ref.current?.closest(".page")?.scrollTo({ top: 0 });
  };
  /** From the list. With a controller, on into the section (its first control), as on a console. */
  const pick = (id: SectionId) => {
    open(id);
    if (document.documentElement.classList.contains("pad")) window.setTimeout(() => document.querySelector<HTMLElement>(".set-card button:not([disabled]), .set-card input:not([disabled]), .set-card select:not([disabled])")?.focus({ preventScroll: true }), 30);
  };
  const reveal = (id: SettingId) => {
    open(SETTINGS[id].section);
    setTarget({ id });
  };
  useEffect(() => onWantSetting((t) => (t.setting ? reveal(t.setting) : t.section && open(t.section))), []); // eslint-disable-line react-hooks/exhaustive-deps

  // Show the setting asked for: scroll to it, focus its control and light it up for a moment.
  // Some (this computer's check, the stores) appear a little after their section does.
  useEffect(() => {
    if (!target) return;
    let timer = 0;
    let lit: HTMLElement | null = null;
    const until = Date.now() + 2500;
    const look = () => {
      const el = document.getElementById(`set-${target.id}`);
      if (!el) {
        if (Date.now() < until) timer = window.setTimeout(look, 60);
        return;
      }
      lit = el;
      el.scrollIntoView({ block: "center" });
      el.querySelector<HTMLElement>("input:not([disabled]), select:not([disabled]), button:not([disabled])")?.focus({ preventScroll: true });
      el.classList.add("set-found");
      timer = window.setTimeout(() => el.classList.remove("set-found"), 2200);
    };
    timer = window.setTimeout(look, 0);
    return () => {
      window.clearTimeout(timer);
      lit?.classList.remove("set-found");
    };
  }, [target]);

  // "/" or Ctrl+F: the search box.
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      const typing = !!t?.closest?.("input:not([type=checkbox]), textarea, select");
      const find = (e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "f";
      if (!find && (e.key !== "/" || typing || e.ctrlKey || e.metaKey || e.altKey)) return;
      if (document.querySelector('[role="dialog"]')) return;
      e.preventDefault();
      search.current?.focus();
      search.current?.select();
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, []);

  const save = async (patch: Partial<Settings>) => {
    try {
      setOverview(await api.saveSettings({ ...overview.settings, ...patch }));
      return true;
    } catch (e) {
      toast((e as Error).message);
      return false;
    }
  };

  const searching = !!q.trim();
  const found = searching ? findSettings(q, isDesktop) : [];
  const here = SECTIONS.find((s) => s.id === section)!;
  const note = (id: SectionId) =>
    id === "about" && update.info?.release ? <span className="pill accent">New</span> : id === "accounts" && !overview.hasKey ? <span className="pill warn">Set up</span> : null;
  const props: SectionProps = { ctx, save };
  const showList = !narrow || (!inside && !searching);
  const showBody = !narrow || inside || searching;

  return (
    <div className="page set-page">
      <div className="page-head set-head">
        <h1>Settings</h1>
        <div className="set-search">
          <Search size={16} aria-hidden="true" />
          <input
            ref={search}
            value={q}
            placeholder="Search settings"
            aria-label="Search settings"
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") setQ("");
              else if (e.key === "Enter" && found.length) reveal(found[0]);
              else if (e.key === "ArrowDown" && found.length) {
                e.preventDefault();
                document.querySelector<HTMLElement>(".set-result")?.focus();
              }
            }}
          />
          {q && (
            <button
              className="icon-btn"
              aria-label="Clear the search"
              onClick={() => {
                setQ("");
                search.current?.focus();
              }}
            >
              <X size={14} />
            </button>
          )}
        </div>
      </div>
      <div className={`set-layout${narrow ? " narrow" : ""}`} ref={ref}>
        {showList && (
          <nav className="set-nav" aria-label="Settings sections">
            {SECTIONS.map((s) => {
              const Icon = ICONS[s.id];
              const on = !narrow && !searching && s.id === section;
              return (
                <button key={s.id} className={on ? "active" : ""} aria-current={on ? "true" : undefined} onClick={() => pick(s.id)}>
                  <Icon size={17} />
                  <span className="grow">
                    {s.label}
                    {narrow && <span className="muted small">{s.about}</span>}
                  </span>
                  {note(s.id)}
                  {narrow && <ChevronRight size={16} className="muted" />}
                </button>
              );
            })}
          </nav>
        )}
        {showBody && (
          <div className="set-body">
            {searching ? (
              <Results q={q} found={found} onPick={reveal} />
            ) : (
              <>
                {narrow && (
                  <button className="btn sm ghost set-back" onClick={() => setInside(false)}>
                    <ChevronLeft size={15} /> All settings
                  </button>
                )}
                <div className="set-title">
                  <h2>{here.label}</h2>
                  <p>{here.about}</p>
                </div>
                {section === "accounts" && <AccountsSection {...props} />}
                {section === "downloads" && <DownloadsSection {...props} />}
                {section === "storage" && <StorageSection {...props} />}
                {section === "appearance" && <AppearanceSection {...props} />}
                {section === "general" && <GeneralSection {...props} />}
                {section === "deck" && <DeckSection {...props} />}
                {section === "ai" && <AiSettings toast={toast} />}
                {section === "help" && <HelpSection {...props} />}
                {section === "about" && <AboutSection {...props} />}
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

function Results({ q, found, onPick }: { q: string; found: SettingId[]; onPick: (id: SettingId) => void }) {
  if (!found.length)
    return (
      <div className="empty">
        <Search size={28} />
        <p>No setting matches “{q.trim()}”. Try another word, or press Ctrl+K to look through games, profiles and mods too.</p>
      </div>
    );
  return (
    <div className="panel set-card set-results" role="list" aria-label="Settings found">
      <p className="sr-only" role="status">
        {found.length === 1 ? "1 setting" : `${found.length} settings`} found
      </p>
      {found.map((id) => (
        <button
          key={id}
          role="listitem"
          className="set-result"
          onClick={() => onPick(id)}
          onKeyDown={(e) => {
            const to = e.key === "ArrowDown" ? e.currentTarget.nextElementSibling : e.key === "ArrowUp" ? e.currentTarget.previousElementSibling : null;
            if (!to) return;
            e.preventDefault();
            if (to.matches(".set-result")) (to as HTMLElement).focus();
            else document.querySelector<HTMLElement>(".set-search input")?.focus();
          }}
        >
          <span className="set-what">
            <b>{SETTINGS[id].title}</b>
            <span>{SETTINGS[id].hint}</span>
          </span>
          <span className="pill">{sectionLabel(SETTINGS[id].section)}</span>
          <ChevronRight size={16} className="muted" />
        </button>
      ))}
    </div>
  );
}
