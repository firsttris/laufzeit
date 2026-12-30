---
title: Deine Windows-Spiele unter Linux
description: >-
  Spiele-Launcher für Linux: deine Windows-Spiele mit Wine und Proton, auch von Epic, GOG und Amazon, in
  einer Bibliothek. Ein Rundgang in Bildern.
image: social-preview.png
hide:
  - navigation
  - toc
---

<!-- Die deutsche Fassung von ../index.md: gleiche Anker, Bilder aus dem Ordner darüber.
     Seiten, die es nur auf Englisch gibt, sind mit ../ verlinkt. -->

<div class="showcase-hero" markdown>

![](../assets/icon.svg){ .showcase-logo width="80" height="80" }

<p class="showcase-kicker">Der Spiele-Launcher für Wine und Proton</p>

# Deine Windows-Spiele unter Linux. <span class="showcase-accent" style="display: inline-block">Eine Bibliothek, ein Klick.</span> { #your-windows-games-on-linux-one-library-one-click }

<p class="showcase-claim">Deine eigenen Spiele neben denen von Epic, GOG und Amazon, mit Covern und
Trailern. Laufzeit richtet Wine und Proton ein, du musst kein Startskript bearbeiten.</p>

[Loslegen](../getting-started.md){ .md-button .md-button--primary } [Herunterladen](https://github.com/firsttris/laufzeit/releases/latest){ .md-button }

<p class="showcase-note" markdown>Kostenlos und Open Source · kein Konto, keine Telemetrie · AppImage, deb, rpm und Flatpak · [Alle Funktionen im Detail](../user-guide.md)</p>

</div>

<div class="showcase-shot showcase-shot--hero" markdown>
![Laufzeit in Bewegung: die Bibliothek, die Seite eines Spiels mit Beschreibung und Bildern, die Statistik und Big Picture](../demo.webp){ width="960" height="600" }
</div>

<div class="showcase-feature" markdown>
<div markdown>
<span class="showcase-kicker">Jedes Spiel</span>

## Eine eigene Seite { #a-page-of-its-own }

Worum es geht, mit Bildern und Trailern; wie gut es laut ProtonDB läuft und ob umu-protonfixes
Korrekturen dafür hat; wie lange du es gespielt hast. Runner, MangoHud, GameMode und Gamescope
schaltest du direkt dort um, und jedes Spiel behält sein eigenes Prefix und seine Einstellungen.

[Die Seite eines Spiels](../user-guide.md#the-games-page)
</div>
<div class="showcase-shot" markdown>
![Die Seite eines Spiels: Grafik, Beschreibung, Bilder, Entwickler und Genres, Spielzeit und wie gut es läuft](../screenshot-game.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature showcase-feature--flip" markdown>
<div markdown>
<span class="showcase-kicker">Auf dem Sofa</span>

## Big Picture, für den Controller { #big-picture-for-a-controller }

Große Cover, deine Favoriten und was du zuletzt gespielt hast, alles mit dem Steuerkreuz. Auf dem
Steam Deck startet es im Spielmodus von selbst. Es ist dieselbe Bibliothek, und alle Einstellungen
stehen weiterhin auf der Seite des Spiels.

[Big Picture](../user-guide.md#big-picture)
</div>
<div class="showcase-shot" markdown>
![Big Picture: große Cover in Reihen, darüber Bild und Beschreibung des gewählten Spiels](../screenshot-big-picture.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature" markdown>
<div markdown>
<span class="showcase-kicker">Stores</span>

## Epic, GOG und Amazon neben deinen eigenen Spielen { #epic-gog-and-amazon-next-to-your-own-games }

Verbinde deine Konten, und ihre Spiele erscheinen in der Bibliothek, mit einem Klick installiert:
eigenes Prefix, dein neuestes Proton, das Cover aus dem Store. Discs und Setup-Dateien installierst du
genauso, in ein Prefix deiner Wahl.

[Stores](../user-guide.md#stores-epic-games-gog-amazon) · [Setup-Programme](../user-guide.md#installing-a-game-from-its-setup-program)
</div>
<div class="showcase-shot" markdown>
![Downloads: zwei Store-Spiele werden installiert, mit Fortschritt](../screenshot-downloads.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature showcase-feature--flip" markdown>
<div markdown>
<span class="showcase-kicker">Runner</span>

## Proton-GE mit einem Klick { #proton-ge-in-one-click }

Proton-GE, Proton-CachyOS und Wine aus ihren GitHub-Releases, mit geprüfter Prüfsumme. Spiele starten
über umu-launcher in der Steam Linux Runtime, so wie Steam Proton startet; reines Wine bekommt DXVK,
VKD3D-Proton und wine-mono von selbst.

[Runner](../user-guide.md#runners)
</div>
<div class="showcase-shot" markdown>
![Runner herunterladen: Proton-GE-Versionen mit Datum und Größe, Wine und Proton-CachyOS als Reiter](../screenshot-runner-downloads.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature" markdown>
<div markdown>
<span class="showcase-kicker">Feintuning</span>

## Einmal einstellen, je Spiel überschreiben { #set-it-once-override-it-per-game }

MangoHud mit Vorlagen und Live-Vorschau, Gamescope, GameMode, vkBasalt, Energieprofile und jeder
`PROTON_*`-Schalter, den dein Runner kennt. Die Vorgaben gelten für alle Spiele, jedes Spiel darf sie
ändern.

[Einstellungen für Spiele](../user-guide.md#game-settings)
</div>
<div class="showcase-shot" markdown>
![Die Overlay-Einstellungen: MangoHud-Vorlagen, Live-Vorschau, Position, Farben und die angezeigten Werte](../screenshot-settings.png){ width="1280" height="800" loading="lazy" }
</div>
</div>

<div class="showcase-feature showcase-feature--flip" markdown>
<div markdown>
<span class="showcase-kicker">Kommandozeile & KI-Agenten</span>

## Sag, was du willst. Schau zu, wie es passiert. { #say-what-you-want-watch-it-happen }

Alles, was das Fenster kann, kann `laufzeit` auf der Kommandozeile, mit JSON für Skripte und Agenten.
Gib [Claude Code](https://claude.com/claude-code) deine Spieleordner: Es fügt jedes Spiel mit passendem
Runner und Prefix hinzu, findet die protonfixes, sucht die Cover aus und notiert, was es gelernt hat.
Das offene Fenster zeigt jede Änderung innerhalb einer Sekunde.

[Kommandozeile & KI-Agenten](../cli.md)
</div>
<div markdown>

```text
Du:    Füge alle Spiele unter /mnt/games/ hinzu und
       prüfe, ob jedes startet.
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

<div class="showcase-center" markdown>

<span class="showcase-kicker">Außerdem</span>

## Alles rund ums Spiel { #everything-around-the-game }

</div>

<div class="showcase-cards" markdown>
<div markdown>
**🍷 Prefixe**

Neue anlegen oder die von Steam, Lutris, Bottles und PortProton so verwenden, wie sie sind.
winetricks, `winecfg` und `regedit` aus der App.
[Prefixe](../user-guide.md#prefixes)
</div>
<div markdown>
**🖼️ Cover und Steam**

Cover, Banner und Logos von SteamGridDB. Jedes Spiel als Steam-fremdes Spiel in Steam, für Big Picture
und das Steam Deck.
[Cover](../user-guide.md#artwork) · [Steam](../user-guide.md#steam-integration)
</div>
<div markdown>
**🗂️ Deine Bibliothek, sortiert**

Kategorien, Favoriten und ausgeblendete Spiele als Filter über der Bibliothek, ein Spiel kann in
mehreren sein.
[Kategorien](../user-guide.md#favorites-categories-and-hidden-games)
</div>
<div markdown>
**💾 Sicherung**

Bibliothek, Einstellungen, Kategorien, Spielzeiten und Cover in einer Datei. Vor jeder
Wiederherstellung sichert Laufzeit, so lässt sie sich rückgängig machen.
[Sichern und wiederherstellen](../user-guide.md#backup-and-restore)
</div>
</div>

<div class="showcase-center" markdown>

## Warum Laufzeit? { #why-laufzeit }

<p class="showcase-claim">Deine Windows-Spiele neben deiner Steam-Bibliothek, ohne Startskripte zu bearbeiten.</p>

</div>

<div class="showcase-cards showcase-cards--six" markdown>
<div markdown>
**🍷 Deine Prefixe bleiben deine**

Laufzeit verwendet vorhandene Prefixe an Ort und Stelle und löscht nie von sich aus ein Spiel oder
Prefix.
</div>
<div markdown>
**🔐 Geprüfte Downloads**

Runner und Store-Werkzeuge kommen mit Prüfsumme aus ihren eigenen Releases, die Werkzeuge in fest
vorgegebenen Versionen.
</div>
<div markdown>
**🐧 Nativ unter Linux**

Eine kleine Desktop-App mit Tray-Symbol, auf Deutsch und Englisch, als AppImage, deb, rpm oder
Flatpak.
</div>
<div markdown>
**🤖 Für Agenten gemacht**

Ein Befehl für alles, was das Fenster kann, ein Skill, der es Claude Code beibringt, und Notizen je
Spiel fürs nächste Mal.
</div>
<div markdown>
**🧪 Getestet statt geraten**

Mit einem Computer-Use-Werkzeug startet der Agent jedes Spiel, schaut auf den Bildschirm und markiert
es als läuft, läuft mit Problemen oder läuft nicht.
</div>
<div markdown>
**💚 Open Source**

GPL-3.0, kein Konto, keine Telemetrie. Fehlerberichte, Ideen und Pull Requests sind willkommen.
</div>
</div>

<div class="showcase-hero" markdown>

## Deine Spiele. <span class="showcase-accent">Dein Linux.</span> { #your-games-your-linux }

<p class="showcase-claim">Für alle, deren Spiele von GOG, Epic, Amazon, itch.io oder ganz ohne Store
einfach laufen sollen.</p>

[Loslegen](../getting-started.md){ .md-button .md-button--primary } [Lass es einen Agenten machen](../cli.md#working-with-an-ai-agent){ .md-button } [Quellcode auf GitHub](https://github.com/firsttris/laufzeit){ .md-button }

</div>
