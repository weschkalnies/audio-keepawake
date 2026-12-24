# audio-keepawake

Spielt einen sehr tiefen, leisen Ton, damit Aktivlautsprecher bei leiser Musik nicht in den Standby gehen.

    audio-keepawake list                  Ausgabegeräte anzeigen
    audio-keepawake                       Standardgerät wach halten
    audio-keepawake -d C-Media            bestimmtes Gerät (Teil von Name oder ID)
    audio-keepawake -f 20 -a 2            20 Hz bei 2 % Pegel
    audio-keepawake save -d C-Media -f 20 -a 2    Werte dauerhaft speichern
    audio-keepawake config                        Dateipfad und geltende Werte anzeigen

Ohne Konfiguration gelten 15 Hz bei 1 %. Beenden mit Strg+C.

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

## Lizenz

[MIT](LICENSE)
