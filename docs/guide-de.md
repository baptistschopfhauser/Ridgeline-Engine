# Ridgeline Engine · Bedienung und Kompatibilität

[Zurück zur Übersicht](../README.md)

## Lokalen Editor aktualisieren

Im Arbeitsordner startet **Ridgeline.exe** das Projekt aus dem benachbarten Ordner **project-data**. Der Editor in **Builds\Ridgeline-Lighting** öffnet die separate Lichtgalerie. **dist** enthält die ZIP-Pakete. **Archive** enthält frühere Versionen, **backups** die Projektsicherungen.

Für ein Update aus dem Quellcode schließt du den Editor und führst im Arbeitsordner mit dem Unterordner **Ridgeline-Engine** diesen PowerShell-Befehl aus.

~~~powershell
.\Ridgeline-Engine\ci\Install-Editor.ps1 -Workspace .
~~~

Der Befehl baut den lokalen Rust-Code mit Cargo im Offline-Modus. Er vergleicht die Prüfsummen, sichert die bisherige EXE bei Bedarf unter **Archive\Editors** und ersetzt nur die EXE im Arbeitsordner. Die Projektdateien bleiben erhalten. Ein normales Cargo-Build aktualisiert lediglich das Build-Verzeichnis im Repository.

## Update für die Lichtgalerie

Im Editor öffnest du die Beleuchtung über **Strg+P** und **Lighting panel**. Bei einer älteren Galerie schaltest du auf **Live** oder drückst **Bake**, um die neuen Reflexionen und Kontaktschatten zu berechnen. Erst das Speichern übernimmt das Backergebnis dauerhaft. Die Schaltfläche **Edge AA** wechselt zwischen automatischer Kantenglättung, Aus und Ein.

![Lichtgalerie mit lokalen Reflexionen](gallery-realtime.png)

## Horizon in Ridgeline 0.16

Entpacke das Editor-Paket in einen eigenen, beschreibbaren Ordner und starte **Ridgeline.exe**. Es enthält ein separates Projekt mit der Lichtgalerie. Du kannst direkt **F5** drücken und mit **Esc** zum Bearbeiten zurückkehren. Die vorhandenen Projekte liegen weiterhin in ihren bisherigen Ordnern.

![Der neue Editor mit Objektsuche](editor.png)

- **Q, W, E und R** stehen standardmäßig für Verschieben, Skalieren, Drehen und Zurücksetzen. Die Werkzeugleiste zeigt die tatsächlich belegten Tasten an.
- Im **Outliner** kannst du nach Namen oder mit `#42` nach einer Objekt-ID suchen. Enter wählt den ersten Treffer. Esc im Suchfeld oder das kleine x entfernt den Filter. Unten im Content-Bereich suchst du unabhängig davon nach Assets.
- **Strg+P** öffnet die Befehlssuche. Über **Lighting panel** erreichst du die Beleuchtung auch bei schmalen Fenstern. **Live** aktualisiert das indirekte Licht im Hintergrund. Nach **Bake** wartest du auf die Bestätigung und speicherst mit Strg+S. **Path PNG** rendert ein Einzelbild im Projektordner unter `project-data/renders`.
- **Planet** oder das Globussymbol öffnet den Flugmodus. Die Tasten **1 bis 4** setzen dich auf 2 m, 10 km, 400 km oder 12.000 km Höhe. Mit WASD bewegst du dich, mit Umschalt fliegst du schneller. Halte die rechte Maustaste und bewege die Maus oder nutze die Pfeiltasten zum Umschauen. Q und E oder das Mausrad ändern die Höhe. R bringt dich zum Startpunkt, Esc zurück zur Szene.

![Flug über dem Planeten](planet.png)

Der Radius beträgt 6.371 km. Die Kontinente sind prozedural erzeugt. Echte Erdgeografie, begehbare Höhenmodelle und ein Sonnensystem stehen noch aus.

## OpenWorld Studio 0.8 compatibility

### Bildrate

Stats öffnet die Live-Messung mit kontinuierlicher Neuberechnung. Uncapped ist voreingestellt. Ein Klick wechselt zwischen 144, 120, 60 FPS und Uncapped. Ohne Stats wird im ruhenden Editor die letzte Ansicht wiederverwendet und die Oberfläche seltener gezeichnet. CPU misst die 3D-Berechnung einschließlich Skalierung. FPS zählt gezeichnete Fensterbilder. Die Simulation bleibt bei 60 Hz und interpoliert Fahrzeug und Kamera für die Anzeige.

### Im Editor spielen

Play oder F5 startet die aktuelle Szene am eingestellten Startpunkt. Play Here oder Umschalt+F5 nimmt die X/Z-Position der Kamera und ihre Blickrichtung. Das Fahrzeug startet auf Bodenhöhe. WASD steuert das Spiel. Mit Leertaste pausieren, Step für einen Simulationsschritt, R für Neustart und Esc oder F5 für die Rückkehr zum Editor. Änderungen aus dem Testlauf werden verworfen. Der Spielzoom ist unabhängig vom Editor.

Levels → City Run lädt eine Strecke mit 260 Objekten und 40 Sammelwürfeln. Strg+Z kehrt zur vorherigen Szene zurück. Die Renderauflösung startet im Auto-Modus bei 100 Prozent und sinkt nach sechs Renderzeiten über 12 ms schrittweise. Für feste Auflösung unter Stats auf Auto klicken. Mit cargo test --release measure_editor -- --ignored --nocapture lassen sich die CPU-Zeiten ohne Fensterausgabe messen.


Die perspektivische Editorkamera bleibt mindestens 1,2 Einheiten über dem Boden. Die Straße wird bis zum Horizont berechnet.

### Freie Kamera im Editor

Halte im Szenenfenster die rechte Maustaste und bewege die Maus zum Umschauen. W/S fliegt in Blickrichtung vor und zurück, A/D seitlich, E nach oben und Q nach unten. Umschalt verdreifacht das Tempo. Das Mausrad regelt die Grundgeschwindigkeit. Loslassen beendet den Flug. Dann sind Q/W/E wieder die Objektwerkzeuge. F rahmt die Auswahl ein.

Strg + 1, 2 oder 3 speichert eine Ansicht für die aktuelle Sitzung. Die Ziffer allein ruft sie ab. Die Kamera ändert weder die Szene noch den Spielstartpunkt.


Nativer Rust-Editor mit wiederverwendbarer Engine, CPU-Renderer und eigenständigem Player. Unter Windows startet OpenWorld-Studio.exe direkt. Wähle einen beschreibbaren Ordner. Ohne gespeicherte Szene öffnet sich nach dem Laden der Starter-Dateien die Demo. Eigene Projekte kannst du mit dem Parameter `--project "Ordner"` getrennt halten.

## Einstieg

1. Unter Levels öffnet Demo track die Beispielszene. Blank erzeugt eine leere Szene mit freier Kamera. Öffnen lässt sich mit Undo zurücknehmen.
2. F5 startet Play. In der Demo sammelst du mit W die vier goldenen Objekte. A und D lenken, S bremst. Leertaste pausiert, R startet neu und Esc beendet die Probe. Im exportierten Player schließt Esc das Fenster.
3. Im Editor bewegen IJKL die Kamera, U/O drehen sie und das Mausrad zoomt. F zentriert die Auswahl. Unten links im Bild wechselst du zwischen Perspektive und Orthografie.
4. Q aktiviert Verschieben, W Skalieren, E Drehen. Ziehe am Objekt oder an einem farbigen Achsengriff. Die Pfeiltasten bearbeiten die Auswahl, Umschalt mit hoch oder runter die dritte Achse. R setzt nur den aktiven Transformationsbereich zurück (Position zur Weltmitte auf Bodenhöhe, Größe auf Importmaß oder Drehung auf null). Strg+Z macht dies rückgängig. Q zeigt Pfeile, W quadratische Griffe und E Drehringe. Bei Q bewegst du das Objekt mit Umschalt beim freien Ziehen in der Höhe. Beim Ziehen am Ring rastet E mit Umschalt alle 15 Grad ein. Unter Transform kannst du Werte anklicken und mit Enter bestätigen. Step schaltet zwischen 0,1, 0,5 und 1 um. Strg+D dupliziert, Entf löscht, Strg+Z und Strg+Y machen Änderungen rückgängig oder wiederholen sie.
5. Unter Game wählst du den Spielmodus, setzt den Startpunkt aus der Kameraposition und weist Statik, Drehung, Schweben oder Sammelverhalten zu. Play arbeitet auf einer Kopie der Szene.
6. Strg+S speichert in project-data/scene.json. Unter Levels erzeugt Save copy as mit Enter eine benannte Kopie. Drei automatische Sicherungen rotieren bei Änderungen im aktiven Editor etwa einmal pro Minute. Szenenkopien verweisen auf Assets im selben Projekt.

## Content Browser

Windows unterstützt Import, Strg+I und das Ablegen von Dateien aus dem Explorer. Auf beiden Systemen kannst du Dateien unter project-data/assets ablegen. Refresh oder Strg+R liest sie neu ein. Der Editor prüft Änderungen auch im Hintergrund. Klicke eine Modellkarte zum Platzieren und eine Textur zum Zuweisen an die Auswahl an. Rechtsklick öffnet Vorschau, Modellaustausch, Ordnerfilter und Verwendungsnachweis. Leere die Suche mit Klick ins Suchfeld und Esc.

Unter Material lassen sich ein sechsstelliger RGB-Hexwert, UV-Wiederholungen und Boxkollision einstellen. Issues zeigt Importfehler und fehlende Referenzen. Relink übernimmt für geänderte Inhalte mit gleichem Pfad die neue ID. Prüfe danach die Szene und speichere sie. Undo stellt die frühere ID wieder her, die ursprüngliche Datei musst du separat aufbewahren.

| Format | Umfang |
| --- | --- |
| OBJ | Statische Geometrie, UVs und relative Indizes. Materialien separat zuweisen |
| FBX | Erste statische Geometrie, ASCII- und Binär-Arrays inklusive zlib, einfache UV-Zuordnungen |
| GLB 2.0 | Erstes Mesh, Dreiecke mit Float-Positionen und optionalen Float-UVs, erste eingebettete PNG- oder JPEG-Basistextur |
| STL | ASCII und binär |
| PNG | 8 Bit pro Kanal ohne Interlacing |
| JPG, JPEG | Baseline mit einem Scan, Grau oder YCbCr |
| BMP, TGA | 24 oder 32 Bit, BMP unkomprimiert, TGA auch RLE |

Der Import normalisiert die längste Modellseite auf fünf Einheiten. Ein Objekt verwendet ein Material. Skelette, Animationen, externe GLB-Ressourcen, vollständige FBX-Szenenhierarchien und komplexe Shader fehlen. Polygone werden als Dreiecksfächer verarbeitet. Trianguliere konkave Flächen vor dem Export. Die Grenzen liegen bei 32 MiB pro Datei, 200.000 Dreiecken pro Modell, 4096 × 4096 Pixeln und 2.000 Szenenobjekten. Der Browser erfasst bis zu 1.024 unterstützte Dateien und rund 256 MiB dekodierte Daten.

## Leistung und Export

Stats zeigt die Bildrate des Fensters und die CPU-Zeit der letzten Neuberechnung. Der Profiler erfasst bis zu 90 Neuberechnungen. Scale schaltet zwischen 100, 75, 50 Prozent und Auto um. Unveränderte Ansichten werden wiederverwendet. Sehr kleine oder aufwendige Modelle können als Quader erscheinen. Bei erschöpftem Rasterbudget können Dreiecke fehlen. Die Beleuchtung ist vereinfacht, die Schatten sind angenäherte Bodenflächen.

Build exportiert die aktuelle Szene in einen neuen Ordner Builds/Player-... mit Programm, player.mode und den benötigten Dateien. Gib immer den gesamten Ordner weiter. Ein Build läuft auf der Plattform, auf der er erstellt wurde. Der Player verwendet dieselbe native Binärdatei im Spielmodus.

## Aus dem Quellpaket bauen

Benötigt werden aktuelles stabiles Rust mit Cargo und ein Systemlinker. Das ZIP enthält die Rust-Abhängigkeiten im Ordner vendor. Die Datei .cargo/config.toml muss beim Entpacken erhalten bleiben. Im entpackten Hauptordner ausführen.

    cargo test --release --frozen
    cargo build --release --frozen

Windows x64 benötigt die MSVC-Buildtools. Starte target/release/openworld-engine.exe. Unter Linux brauchst du X11 oder XWayland und die Entwicklungsbibliothek libX11, auf Debian/Ubuntu etwa über `sudo apt install build-essential libx11-dev`. Starte `./target/release/openworld-engine`. Der Linux-Start wurde auf dem Windows-Entwicklungsrechner nicht verifiziert.

Weitere Startoptionen sind --import DATEIEN, --validate für gespeicherte Szenen, --build, --build-demo und --smoke für einen kurzen Fensterstart. Stelle bei Bedarf --project ORDNER voran. Die Engine-API steht im Rust-Crate openworld_engine zur Verfügung. Ein ausführbares Beispiel steht am Anfang von src/lib.rs.
