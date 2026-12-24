# audio-keepawake

Spielt einen sehr tiefen, leisen Ton, damit Aktivlautsprecher bei leiser Musik nicht in den Standby gehen.

## Warum es das gibt

Ich habe ein Teufel C200 am PC und hatte jahrelang dasselbe Problem, unter Windows und unter Linux:
Weil ich eher leise Musik höre, hält die Energiesparfunktion das Signal für Stille und schaltet das System ständig ab.
Eine Einstellung, um das abzuschalten, habe ich nicht gefunden. Deshalb dieses Programm.

## Download

Fertige Programme gibt es unter [Releases](https://github.com/weschkalnies/audio-keepawake/releases):

- Windows: `audio-keepawake-windows-x86_64.zip`
- macOS ab 14.2: `audio-keepawake-macos-apple-silicon.tar.gz`, für Macs mit Intel-Prozessor `audio-keepawake-macos-intel.tar.gz`
- Linux: `audio-keepawake-linux-x86_64.tar.gz`

Entpacken und im Terminal starten. Die Programme sind nicht signiert, deshalb warnen Windows und macOS beim ersten Start.
Unter Windows geht es über "Weitere Informationen" und "Trotzdem ausführen" weiter,
unter macOS über Systemeinstellungen, "Datenschutz & Sicherheit", "Dennoch öffnen".

## Benutzung

    audio-keepawake list                  Ausgabegeräte anzeigen
    audio-keepawake                       Standardgerät wach halten
    audio-keepawake -d C-Media            bestimmtes Gerät (Teil von Name oder ID)
    audio-keepawake -f 20 -a 2            20 Hz bei 2 % Pegel
    audio-keepawake save -d C-Media -f 20 -a 2    Werte dauerhaft speichern
    audio-keepawake config                        Dateipfad und geltende Werte anzeigen

Ohne Konfiguration gelten 15 Hz bei 1 %. Beenden mit Strg+C.

## Autostart

    audio-keepawake autostart on -d C-Media    Werte speichern, bei jeder Anmeldung starten
    audio-keepawake autostart status           Zustand anzeigen
    audio-keepawake autostart off              Autostart entfernen und Programm beenden

Das Programm läuft sofort und nach jeder Anmeldung im Hintergrund, Administratorrechte sind nicht nötig.
Die Programmdatei vorher an einen festen Ort legen. Wird sie verschoben, `autostart on` erneut ausführen.
Nach Änderungen an der Konfiguration ebenfalls `autostart on` ausführen, das startet das Programm neu.

- Linux: systemd-User-Dienst `audio-keepawake.service`
- macOS: LaunchAgent in `~/Library/LaunchAgents`
- Windows: Registry-Eintrag unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`

## Konfiguration

`audio-keepawake save` legt die Datei an, danach lässt sie sich auch von Hand ändern:

- Linux: `~/.config/audio-keepawake/config.toml`
- Windows: `%APPDATA%\audio-keepawake\config.toml`
- macOS: `~/Library/Application Support/audio-keepawake/config.toml`

Optionen auf der Kommandozeile haben Vorrang. Änderungen gelten nach einem Neustart des Programms.

## Grenzen

| Frequenz | Höchster Pegel |
|---|---|
| 10 bis 40 Hz | 5 % |
| über 40 bis 20000 Hz | 1 % |

Andere Werte lehnt das Programm ab. Die Grenzen sind vorsichtig gewählt, aber keine Garantie:
Wie stark der Lautsprecher belastet wird, hängt auch von der Lautstärke am Verstärker ab.
Zwischen etwa 20 und 16000 Hz kann der Ton hörbar sein, sehr hohe Töne hören Kinder und Haustiere.

## Wenn der Lautsprecher trotzdem abschaltet

Zuerst `-a` in kleinen Schritten erhöhen, dann `-f` auf 20 bis 30.
Ist ein Brummen zu hören oder bewegt sich die Subwoofer-Membran sichtbar, wieder zurückgehen.
System- und Gerätelautstärke wirken auch auf den Ton, stummgeschaltet hilft er nicht.

## Bauen

    cargo build --release

Unter Linux werden die ALSA-Entwicklungsdateien benötigt (Debian/Ubuntu: `libasound2-dev`).

## Unterstützen

Wenn dir das Programm hilft: [Buy me a coffee](https://buymeacoffee.com/weschkalnies)

## Lizenz

[MIT](LICENSE)
