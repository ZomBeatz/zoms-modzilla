# Changelog

## 0.0.10

**Mods from older collections get their installer options from the collection.**

- **Use the collection's options:** the check says how many of a collection's mods are waiting for installer options, and one button sets them up the way the collection's maker did.
- **Play does it too:** a collection added before the app could read those options gets them the next time you press Play or put its mods in.
- **Updated mods keep the maker's options** when the newer installer still has all of them, and options you chose yourself are never changed.
- Fixed: installers with a very large options file (over 4 MB) couldn't be opened.

## 0.0.9

**The check finds far more of what breaks a modded game, with fewer false alarms.**

- **Wrong versions are caught before you play:** in Skyrim Special Edition, Fallout 4 and Starfield, the check says when the script extender, Address Library or a mod's plugin (.dll) is made for another version of your game.
- **Crash logs name the likely mod:** after a crash in Skyrim or Fallout 4, the profile reads the log from Crash Logger, Trainwreck, Buffout 4 or .NET Script Framework, lists up to three suspects, and offers to test without them.
- **Stardew Valley mods are checked before SMAPI starts:** missing or outdated mods they need, a SMAPI or game that's too old, and the same mod in twice.
- **Fixed mods landing in the wrong folder:** a download with only an F4SE, Music or Materials folder, a loose Cyberpunk .archive, a REDmod, and mods for Bannerlord, RimWorld, The Witcher 3 and Unreal games now go where the game looks.
- **Every file is checked after it goes in:** if some didn't make it into the game, Play stops and says which, instead of starting a half-modded game.
- **Plugin limit:** the check counts full and light plugins, the game's own included, and warns before the game's limit.
- **Broken mods are found:** files deleted from the library, empty or damaged files, installers whose options were never chosen, and downloads with several versions to pick from.
- **Plugin order now works in Oblivion, Fallout 3 and New Vegas,** which load plugins by their files' dates.
- The check notices a missing loader even when another profile's copy is in the game now, and sees when MelonLoader mods lack MelonLoader.
- Lua errors in UE4SS mods are traced to the right mod.
- Fewer false alarms: masters are no longer called late, identical files aren't conflicts, SMAPI is only asked for in Stardew Valley, and Fallout 4's own bink2w64.dll no longer asks for a launch option.
- A profile no longer looks out of date just because the game saved its settings.

## 0.0.8

**Browse GameBanana, mod.io and CurseForge too, and search the rebuilt Settings page.**

- **Browse has a switch for every store:** Nexus Mods, Thunderstore, GameBanana, mod.io and CurseForge, and it remembers which one you used last for each game.
- **Settings is rebuilt:** nine short sections instead of one long page, with a search that opens the right section and lights up the setting you picked (press / to search).
- **Thunderstore games in Add game:** games Steam has installed that are on Thunderstore (R.E.P.O., Lethal Company and the like) are ready to add in one click, and the search covers Thunderstore too, with no Nexus Mods key needed.
- **GameBanana needs no account;** mod.io and CurseForge each take a key of your own in Settings › Accounts, kept in a file only you can read.
- **Mods from every store go into the same library and profiles,** checked against the store's checksum where it gives one, and Get can put them straight into a profile.
- CurseForge mods whose makers keep them to CurseForge's own site and app show, with a button to open them there.
- Fixed on the Steam Deck: the D-pad couldn't leave the search box on Thunderstore's Browse, Mod settings and tModLoader.
- **Check for updates** is in Settings › About and updates, which shows a badge when a new version is out.
- Request saver and the save snapshots before playing are in Settings too, and each game's folder and Linked or Copied are in one place under Storage.
- Buttons that send you to Settings, and Ctrl+K, now open the exact setting.
- Fixed: Ctrl+K didn't find things by related words, like "dark mode" for Theme or a mod by its author.
- A new Help guide covers the stores.

## 0.0.7

**Settings shows your version, with Check now and Update now.**

- **New versions in Settings:** it says which version you have and whether it's the newest, and when it last asked GitHub.
- **Check now** asks straight away instead of waiting for the daily check, and works even with the daily check off.
- **Update now** is there too when a new version is out, with its progress and Restart now, the same as on the banner.
- **Fixed: updates for the AppImage.** 0.0.6's release was missing the file Update now reads; every release has it from now on, so 0.0.6 can update to this one.
- The online demo has a pretend newer version to try: add ?update to its address.

## 0.0.6

**The AppImage updates itself: press Update now when a new version is out.**

- **Update now:** when a newer Zom's Modzilla is out, the AppImage downloads it, checks that it really comes from ZomBeatz Media, and puts it in its own place, then offers Restart now.
- **Only on your press:** nothing is downloaded or installed until you press Update now, and Settings › New versions still turns the check off.
- **Your setup stays:** mods, profiles, settings and the download list are kept, and a copy added to Steam stays added, since the new version takes the same file's place.
- **This version you download by hand** one last time; from here on, updating takes one press.
- The .deb and .rpm still say when a new version is out, with a Download button.

## 0.0.5

**Your mod list is on the first screen of a profile.**

- **Profiles:** a profile's numbers fit on one line and its check starts as one summary line, so the mod list shows without scrolling.
- **Show details** on the check opens every problem and warning, and Show problems (when Play asks first) opens it for you.
- **Mod rows** no longer repeat the mod's name: a file named after its mod shows just its version, as in Downloads.
- **Without an API key,** Downloads says that files wait until you add one, whichever way you download.
- **Browse** no longer says that Nexus Mods can't be searched by name.
- Fixed: the online demo offered "Try it as Premium" after you removed the key.

## 0.0.4

**A tidier Profiles page, Downloads that fit a Steam Deck, and easier to see and read.**

- **Profiles:** Play, Check again and Add mods sit together at the top, the rest is in a More menu, and the profile's switches are in Profile settings, so the mod list starts higher up.
- **Play asks first:** when the check found problems that stop mods working, Play (on the profile or in the sidebar) lists them and offers Show problems or Play anyway.
- **Downloads on a Steam Deck:** in Deck mode, a narrow window or a phone, each file shows its game, progress and buttons underneath, so Pause and Cancel are never off the edge.
- **Easier to see and read:** text is darker in light mode, messages stand out in both modes, and a solid outline shows where the keyboard is in every mode.
- **Card buttons in words:** Library and Games cards name their main buttons, and a ⋯ menu lists the rest, with the arrow keys working inside menus.
- **Settings:** links to each section stay beside the page (on top in a narrow window).
- **Downloads and Activity** start with the game picked in the sidebar, like the other pages, and say how much there is for other games.
- **Phone layout:** the demo and narrow windows get labeled tabs along the bottom, and messages use the full width.
- **Remove key asks first,** since getting the key back means copying it from Nexus Mods again.
- **Clearer words:** "Put mods in game" is now "Put mods in without starting", the sidebar says which drive its free space is for, and Browse says how to find a mod by name.
- **Downloads:** a file named after its mod shows just its version, and screen readers hear each progress bar's mod name.
- **Getting started** shrinks to one line once only one step is left.

## 0.0.3

**Report bugs and ask for features on the ZomBeatz Discord.**

- **Join the Discord:** Settings › About and the Help page have a card that opens the ZomBeatz Discord, where bugs, ideas and game requests go in #modzilla-feedback.
- **Report on GitHub:** for people with a GitHub account, it opens an issue with the app version and the device already filled in.

## 0.0.2

**A new icon, and Send from your phone takes links only.**

- **New icon:** mods in layers inside the ZomBeatz headphones, the newest going in on top.
- **Add to Steam:** the Steam artwork has the new name and icon, where it still said Zom's Nexus.
- **Send from your phone:** it takes download links and mod or collection addresses only, never your API key, because its page isn't encrypted.
- **Demo:** the browser demo has made-up loaders for each game, with the launch options they need.

## 0.0.1

**The first public release: a free mod manager for Linux and the Steam Deck.**

**Downloads**
- Nexus Mods downloads **one at a time**, **several at once** (1 to 8), or **Match my account** (several with Premium, one with a free account), with a speed limit, download hours, and a lower limit for some hours.
- Pause, resume, reorder and **Download now**. Downloads pick up where they stopped, even after closing the app, after a dropped connection, or after the computer sleeps.
- Free accounts click **Slow download** in an in-app Nexus Mods window, one file after another, as Nexus Mods asks. Premium downloads straight from the API.
- **Collections:** paste a collection's address or use its button on the website. Every file is queued, with a profile made from it and the curator's installer choices.
- On battery: new downloads can wait below a charge, and unpacking can wait for the charger.
- **Send from your phone:** scan a QR code to paste your API key or a Mod manager download link on your phone instead of typing it.

**Profiles and Play**
- Profiles per game, in load order. **Play** puts the mods in the game (hard links; the game's own files kept aside and put back), switches Bethesda plugins on, and starts the game. Only what changed moves.
- A conflict check that runs by itself: file overwrites, plugin masters, missing requirements, mods packed a folder too deep, loaders that need a Steam launch option under Proton, and mods older than the last game update.
- Mod installers (FOMOD), load order rules, add-ons over a collection, restore points, notes, tags, mod packs and share codes.
- Saves per profile, save snapshots (before each Play if you like), and checks before Play for a game that keeps closing or Steam Cloud undoing saves.
- Each profile keeps its own mod settings, with an editor.
- **LOOT** plugin sorting for Skyrim, Fallout, Oblivion, Starfield and Morrowind.
- **Baldur's Gate 3:** .pak mods go into its Mods folder and onto its mod list.

**Troubleshooting**
- Quick exits compared with the last good run, loader logs read for errors (SKSE, F4SE, BepInEx, SMAPI and more), Find the problem mod, and Play without mods.
- Optional **AI help** with any service (Claude, or any OpenAI-style one). You see everything that's sent first; answers can suggest buttons you choose to press.

**Game tools** (Games › the wrench on a game)
- **Steam's Play starts SKSE**, F4SE, NVSE, FOSE or OBSE, so script extenders work from Game Mode. The launcher is kept aside and put back.
- **Windows parts in the prefix:** Visual C++, .NET and DirectX parts installed with Protontricks or winetricks, marked when a loader's log says one is missing.
- **Modding tools** (xEdit, BodySlide, Nemesis, Pandora, DynDOLOD…) run in the game's prefix and see the profile's mods. New files a tool makes can be kept as a mod of your own.
- **Loaders:** UE4SS for Unreal Engine games and ReShade in one click; Cyber Engine Tweaks, redscript, RED4ext, SKSE and Address Library from Nexus Mods.

**Library**
- Every mod in its own folder under its game. Updates, endorsing and tracking on Nexus Mods, your own mod files, and **Look inside** a mod: its files, which lose to a later mod, its pictures and readmes.

**More than Nexus Mods**
- **Thunderstore** mods for 343 games (BepInEx, MelonLoader and more), with updates and mod packs; r2modman and Mod Organizer 2 profiles brought across; tModLoader for Terraria; Heroic and Lutris games.

**Steam Deck**
- Deck mode with controller navigation, a first-run setup, **Add to Steam** with artwork (while Steam is closed, with a backup), Steam's keyboard for text boxes, F1–F4 for the back buttons, and a Help page.
- A Decky Loader plugin (`packaging/decky`) to switch profiles from the quick access menu.

**Also**
- Game art from Steam or Nexus Mods, a game picker, find anything (Ctrl+K), drive space bars, a tray icon, start with the computer, app backups, an update check, Flathub packaging files, and a browser demo.
