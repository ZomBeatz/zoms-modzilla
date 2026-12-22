// Every setting, once: its name, its short explanation, the section it's in and other words people
// might type for it. The Settings page takes its text from here, and so do its search, Ctrl+K and
// links from other pages, so a setting that's on the page can always be found.

export type SectionId = "accounts" | "downloads" | "storage" | "appearance" | "general" | "deck" | "ai" | "help" | "about";

export const SECTIONS: { id: SectionId; label: string; about: string }[] = [
  { id: "accounts", label: "Accounts", about: "Nexus Mods, the website's download buttons and other mod stores" },
  { id: "downloads", label: "Downloads", about: "Speed, when to download, retries and unpacking" },
  { id: "storage", label: "Storage", about: "Where mods are kept, and backups" },
  { id: "appearance", label: "Appearance", about: "Theme, size and adult mods" },
  { id: "general", label: "General", about: "Starting up, the tray and the Activity page" },
  { id: "deck", label: "Steam Deck", about: "Game Mode, the controller and tips" },
  { id: "ai", label: "AI help", about: "Optional: ask an AI about a profile" },
  { id: "help", label: "Troubleshooting", about: "This computer, the log and uninstalling" },
  { id: "about", label: "About and updates", about: "Your version, updates, the guide and feedback" },
];

export interface SettingInfo {
  section: SectionId;
  title: string;
  hint: string;
  /** Other words people might look for. */
  words: string;
  /** Only in the app, not in the browser demo. */
  desktop?: true;
}

const define = <T extends Record<string, SettingInfo>>(t: T) => t as Record<keyof T, SettingInfo>;

export const SETTINGS = define({
  nexus: { section: "accounts", title: "Nexus Mods account and API key", hint: "Your personal API key signs you in. It stays on this computer.", words: "api key login log in sign out premium free token requests user remove" },
  keyring: { section: "accounts", title: "Keep the key in my desktop keyring", hint: "In KDE Wallet or GNOME Keyring instead of a file only you can read. It may ask to be unlocked when Zom's Modzilla starts.", words: "password wallet secret security api", desktop: true },
  saver: { section: "accounts", title: "Request saver", hint: "Browse waits for a click before it asks Nexus Mods for anything, so you use fewer of your daily requests.", words: "api limit rate browse quota" },
  links: { section: "accounts", title: "Website download buttons", hint: "Lets Mod manager download on nexusmods.com send files here, even when the app is closed.", words: "nxm nexus mods links vortex browser handler default mod manager" },
  modio: { section: "accounts", title: "mod.io key", hint: "Lets Browse show mods from mod.io.", words: "mod stores store api modio" },
  curseforge: { section: "accounts", title: "CurseForge key", hint: "Lets Browse show mods from CurseForge.", words: "mod stores store api curse forge" },

  mode: { section: "downloads", title: "How files download", hint: "Match my account means several at once with Premium and one at a time with a free account, whose speed is shared anyway.", words: "download mode sequential concurrent parallel queue several one at a time" },
  atOnce: { section: "downloads", title: "Downloads at once", hint: "How many files download at the same time, from 1 to 8.", words: "concurrent parallel simultaneous slots max number" },
  speed: { section: "downloads", title: "Speed limit", hint: "The most all downloads together may use, so games, streams and calls stay smooth.", words: "bandwidth throttle fast slow mb/s internet connection" },
  timed: { section: "downloads", title: "Another speed limit for some hours", hint: "For example a lower limit in the evening, when others at home use the connection.", words: "bandwidth throttle schedule time evening night" },
  hours: { section: "downloads", title: "Download hours", hint: "New downloads only start between these hours. The same hour twice means any time.", words: "schedule time night when" },
  playing: { section: "downloads", title: "While a game is running", hint: "Hold waits to start new downloads. Pause stops all of them until the game closes. Only games started from here are noticed.", words: "gaming playing pause hold lag" },
  battery: { section: "downloads", title: "On battery", hint: "New downloads wait while the battery is below this, until you plug in.", words: "power charge laptop handheld steam deck" },
  resume: { section: "downloads", title: "Unfinished downloads at start", hint: "What happens to them when Zom's Modzilla opens.", words: "resume startup carry on paused continue", desktop: true },
  retry: { section: "downloads", title: "Try again by itself", hint: "When the connection drops, tries again up to 3 times from where it stopped.", words: "retry reconnect fail failed error auto" },
  later: { section: "downloads", title: "Keep trying later", hint: "If that doesn't work, tries again after 5 minutes, 30 minutes and 2 hours.", words: "retry fail failed error auto" },
  verify: { section: "downloads", title: "Check downloads", hint: "Makes sure each file matches Nexus Mods' copy, to catch damaged files. Uses one request per file.", words: "verify checksum md5 hash corrupt damaged" },
  unpack: { section: "downloads", title: "Unpack downloads", hint: "Unpacks zip, 7z and rar files when they finish. Anything still packed is unpacked when you play.", words: "extract unzip archive zip 7z rar" },
  archives: { section: "downloads", title: "Keep archives after unpacking", hint: "Keeps the original file too, so you can unpack it again. Uses more space.", words: "zip delete original disk space extract" },
  charger: { section: "downloads", title: "Unpack on the charger", hint: "On battery, finished downloads stay packed until a profile needs them. Unpacking big mods uses a lot of power.", words: "battery power extract steam deck laptop" },

  library: { section: "storage", title: "Library folder", hint: "Each mod gets its own folder here, under its game.", words: "location directory path drive disk move where mods space" },
  games: { section: "storage", title: "Folder and linking for each game", hint: "Keep a game's mods on another drive, or copy its mods in instead of linking them.", words: "copy mods instead of linking hard link folder of its own per game move drive sd card" },
  snapshots: { section: "storage", title: "Save snapshots before playing", hint: "Copies a game's saves each time you press Play, so you can go back to them.", words: "saves savegame backup snapshot restore" },
  backup: { section: "storage", title: "Backup", hint: "Profiles, notes, tags, restore points, time played and settings in one file. Not the mods themselves or your keys.", words: "export import restore save another computer reinstall transfer", desktop: true },

  theme: { section: "appearance", title: "Theme", hint: "Light, dark, or the same as your computer.", words: "dark mode light mode color colour night" },
  size: { section: "appearance", title: "Size", hint: "How big everything is. Usual is 100% on a desktop and 120% in Steam Deck mode.", words: "scale zoom text font bigger smaller interface" },
  adult: { section: "appearance", title: "Adult mods", hint: "Blur covers their pictures everywhere. Hide also leaves them out of Browse. Your own mods are always listed.", words: "nsfw content blur hide show 18" },

  startup: { section: "general", title: "Start with my computer", hint: "Opens in the background when you sign in to finish downloads, and closes again if there are none.", words: "autostart startup boot login launch", desktop: true },
  tray: { section: "general", title: "Open in the tray", hint: "Waits in the system tray instead of opening its window. Needs a tray.", words: "hidden minimized background startup icon", desktop: true },
  activity: { section: "general", title: "What the Activity page notes", hint: "Problems with profiles always show under Needs attention.", words: "notifications history log events updates played failed" },
  setup: { section: "general", title: "Getting started", hint: "The first-run checklist: your account, the website's buttons, your games and your first mod.", words: "setup tutorial first run welcome checklist help" },

  steam: { section: "deck", title: "Add to Steam", hint: "Puts Zom's Modzilla in your Steam library with artwork, so Game Mode can open it.", words: "library shortcut game mode non-steam big picture", desktop: true },
  deckMode: { section: "deck", title: "Steam Deck mode", hint: "Bigger buttons that you can move between with a controller or the arrow keys. Automatic turns it on for a Steam Deck and in Game Mode.", words: "controller gamepad big picture handheld couch tv d-pad" },
  deckSetup: { section: "deck", title: "Steam Deck setup", hint: "The steps shown the first time on a Steam Deck.", words: "guide first run" },
  deckTips: { section: "deck", title: "Tips for the Steam Deck", hint: "Controls, typing, SD cards, updating and games that won't start.", words: "help keyboard sd card controls proton ge typing" },

  ai: { section: "ai", title: "AI help", hint: "Pick a service, a model and its key.", words: "claude anthropic openai chatgpt gpt gemini ollama lm studio openrouter groq mistral assistant chat model key" },

  computer: { section: "help", title: "This computer", hint: "What's set up and what's missing, with the command to install it.", words: "system check requirements dependencies install missing rar tray notifications protontricks" },
  report: { section: "help", title: "Report for getting help", hint: "Versions, this computer, settings, games, profiles and downloads in one file. Never your keys.", words: "diagnostics support bug issue export", desktop: true },
  logs: { section: "help", title: "Log", hint: "What Zom's Modzilla did and what went wrong. Keys and private links are blanked out.", words: "logs errors debug crash file", desktop: true },
  leave: { section: "help", title: "Before uninstalling", hint: "Takes the mods out of every game and puts each game's own files and your usual saves back. Your library, profiles and settings stay.", words: "uninstall remove clean reset vanilla take mods out", desktop: true },

  updates: { section: "about", title: "Check for updates", hint: "Which version you have, and whether there's a newer one.", words: "update check for updates new version upgrade latest download install" },
  daily: { section: "about", title: "Look for updates every day", hint: "Asks GitHub once a day; only the app's name and version go with it. Nothing is installed until you press Update now.", words: "automatic auto notify new version daily" },
  guide: { section: "about", title: "Guide", hint: "How everything works, on docs.zombeatzmedia.com.", words: "docs documentation manual help website" },
  feedback: { section: "about", title: "Feedback", hint: "Bugs, ideas and game requests go to the ZomBeatz Discord.", words: "discord bug report github email contact support request idea" },
});
export type SettingId = keyof typeof SETTINGS;
export const SETTING_IDS = Object.keys(SETTINGS) as SettingId[];

export const sectionLabel = (id: SectionId) => SECTIONS.find((s) => s.id === id)!.label;

const split = (t: string) => t.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);

/** Settings that match every word typed (each has to start a word), names first, then the other
 * words for a setting, then its explanation. */
export function findSettings(q: string, desktop: boolean): SettingId[] {
  const parts = split(q);
  if (!parts.length) return [];
  const rank = (id: SettingId) => {
    const s = SETTINGS[id];
    const fields: [string[], number][] = [
      [split(s.title), 6],
      [split(s.words), 3],
      [split(sectionLabel(s.section)), 2],
      [split(s.hint), 1],
    ];
    let total = 0;
    for (const p of parts) {
      const best = Math.max(0, ...fields.map(([words, points]) => (words.some((w) => w.startsWith(p)) ? points : 0)));
      if (!best) return 0;
      total += best;
    }
    return total + (split(s.title)[0].startsWith(parts[0]) ? 1 : 0);
  };
  return SETTING_IDS.filter((id) => desktop || !SETTINGS[id].desktop)
    .map((id) => ({ id, n: rank(id) }))
    .filter((x) => x.n > 0)
    .sort((a, b) => b.n - a.n)
    .map((x) => x.id);
}
