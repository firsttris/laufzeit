---
title: The agentic game launcher for Linux
description: >-
  Laufzeit runs your Windows games on Linux with Wine and Proton, and an AI agent such as Claude
  Code can set them up, fix and test them for you. A tour in pictures.
image: social-preview.png
hide:
  - navigation
  - toc
---

<!-- The page to pass on: what Laufzeit does, in pictures. The details are on the linked pages; the
     pictures come from bun run screenshots (development.md#screenshots). -->

<div class="showcase-hero" markdown>

![](assets/icon.svg){ .showcase-logo width="80" height="80" }

<p class="showcase-kicker">Windows games on Linux, with Wine and Proton</p>

# Hand your games to an agent. <span class="showcase-accent">Then play.</span>

<p class="showcase-claim">Laufzeit is a game launcher for Linux that an AI agent can run as well as you:
it adds your games, picks Proton, fixes the ones that won't start and sorts your library, while you
watch the window. Or do it all yourself in a few clicks.</p>

[Get started](getting-started.md){ .md-button .md-button--primary } [Download](https://github.com/firsttris/laufzeit/releases/latest){ .md-button }

<p class="showcase-note" markdown>Free and open source · no account, no telemetry · AppImage, deb, rpm and Flatpak · [Every feature in detail](user-guide.md)</p>

</div>

<div class="showcase-shot showcase-shot--hero" markdown>
![Laufzeit in motion: the library, the page of a game with its description and pictures, the statistics, and Big Picture](demo.webp){ width="960" height="600" }
</div>

<div class="showcase-feature" markdown>
<div markdown>
<span class="showcase-kicker">Command line & AI agents</span>

## Say what you want. Watch it happen.

Everything the window does, `laufzeit` does on the command line, with JSON for scripts and agents.
Give [Claude Code](https://claude.com/claude-code) your game folders and it adds each game with the
right runner and prefix, finds its protonfixes, picks the artwork and writes down what it learned.
The open window shows every change within a second.

[Command line & AI agents](cli.md)
</div>
<div markdown>

```text
You:   Add all games under /mnt/games/ and check
       that each one starts.
Agent: laufzeit runner download proton-ge
       laufzeit umu search "Fallout 4"
       laufzeit game add --name "Fallout 4" \
         --exe ".../Fallout4.exe" --umu-id 377160 \
         --prefix ~/Games/prefixes/fallout4
       laufzeit game artwork "Fallout 4"
       laufzeit game launch "Fallout 4"
       laufzeit library test-status "Fallout 4" works
```

</div>
</div>

<div class="showcase-feature showcase-feature--flip" markdown>
<div markdown>
<span class="showcase-kicker">Every game</span>

## A page of its own

What it's about, with pictures and trailers; how well it runs on ProtonDB, and whether
umu-protonfixes has fixes for it; how long you played it. The runner, MangoHud, GameMode and Gamescope
are switched right there, and every game keeps its own prefix and settings.

[The game's page](user-guide.md#the-games-page)
</div>
<div class="showcase-shot" markdown>
![The page of a game: artwork, description, pictures, developer and genres, play time and how well it runs](screenshot-game.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature" markdown>
<div markdown>
<span class="showcase-kicker">On the couch</span>

## Big Picture, for a controller

Large covers, your favorites and what you played last, all with the D-pad. On the Steam Deck it starts
by itself in Game Mode. It's the same library, with every setting still on the game's page.

[Big Picture](user-guide.md#big-picture)
</div>
<div class="showcase-shot" markdown>
![Big Picture: large covers in rows, with the picture and the description of the chosen game above them](screenshot-big-picture.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature" markdown>
<div markdown>
<span class="showcase-kicker">Stores</span>

## Epic, GOG and Amazon next to your own games

Connect your accounts and their games show up in the library, ready to install with one click: a
prefix of their own, your newest Proton, the store's cover. Discs and setup files install the same
way, into a prefix you choose.

[Stores](user-guide.md#stores-epic-games-gog-amazon) · [Setup programs](user-guide.md#installing-a-game-from-its-setup-program)
</div>
<div class="showcase-shot" markdown>
![Downloads: two store games installing with their progress](screenshot-downloads.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature showcase-feature--flip" markdown>
<div markdown>
<span class="showcase-kicker">Runners</span>

## Proton-GE in one click

Proton-GE, Proton-CachyOS and Wine from their GitHub releases, checksum-verified. Games start
through umu-launcher in the Steam Linux Runtime, the way Steam starts Proton; plain Wine gets DXVK,
VKD3D-Proton and wine-mono by itself.

[Runners](user-guide.md#runners)
</div>
<div class="showcase-shot" markdown>
![Download runner: Proton-GE versions with date and size, Wine and Proton-CachyOS as tabs](screenshot-runner-downloads.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature" markdown>
<div markdown>
<span class="showcase-kicker">Tuning</span>

## Set it once, override it per game

MangoHud with presets and a live preview, Gamescope, GameMode, vkBasalt, power profiles and every
`PROTON_*` switch your runner knows. The defaults apply to all games; any game can change them.

[Game settings](user-guide.md#game-settings)
</div>
<div class="showcase-shot" markdown>
![The overlay settings: MangoHud presets, a live preview, position, colors and the values to show](screenshot-settings.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-center" markdown>

<span class="showcase-kicker">And also</span>

## Everything around the game

</div>

<div class="showcase-cards" markdown>
<div markdown>
**🍷 Prefixes**

Create new ones or reuse those of Steam, Lutris, Bottles and PortProton as they are. winetricks,
`winecfg` and `regedit` from the app.
[Prefixes](user-guide.md#prefixes)
</div>
<div markdown>
**🖼️ Artwork and Steam**

Covers, heroes and logos from SteamGridDB. Any game as a non-Steam game in Steam, for Big Picture
and the Steam Deck.
[Artwork](user-guide.md#artwork) · [Steam](user-guide.md#steam-integration)
</div>
<div markdown>
**🗂️ Your library, sorted**

Categories, favorites and hidden games as chips above the library; an agent sorts hundreds of games
into them for you.
[Categories](user-guide.md#favorites-categories-and-hidden-games)
</div>
<div markdown>
**💾 Backup**

The library, settings, categories, play times and artwork in one file. Laufzeit backs up before a
restore, so a change can be undone.
[Backup and restore](user-guide.md#backup-and-restore)
</div>
</div>

<div class="showcase-center" markdown>

## Why Laufzeit?

<p class="showcase-claim">Your Windows games next to your Steam library, without editing launch scripts.</p>

</div>

<div class="showcase-cards showcase-cards--six" markdown>
<div markdown>
**🤖 Made for agents**

One command for everything the window does, a skill that teaches Claude Code how, and notes per game
for the next time.
</div>
<div markdown>
**🧪 Tested, not guessed**

With a computer-use tool, the agent starts each game, looks at the screen and marks it as working,
working with issues or broken.
</div>
<div markdown>
**🍷 Your prefixes stay yours**

Laufzeit uses existing prefixes where they are and never deletes a game or prefix on its own.
</div>
<div markdown>
**🔐 Checked downloads**

Runners and store tools come at pinned versions with checksums, from their own releases.
</div>
<div markdown>
**🐧 Native on Linux**

A small desktop app with a tray icon, in English and German, as AppImage, deb, rpm or Flatpak.
</div>
<div markdown>
**💚 Open source**

GPL-3.0, no account, no telemetry. Bug reports, ideas and pull requests are welcome.
</div>
</div>

<div class="showcase-hero" markdown>

## Your games. <span class="showcase-accent">Your Linux.</span>

<p class="showcase-claim">For everyone who wants their GOG, Epic, Amazon, itch.io and standalone games to just run.</p>

[Get started](getting-started.md){ .md-button .md-button--primary } [Let an agent do it](cli.md#working-with-an-ai-agent){ .md-button } [Source on GitHub](https://github.com/firsttris/laufzeit){ .md-button }

</div>
