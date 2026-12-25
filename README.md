# audio-keepawake

Spielt alle paar Minuten ein kurzes, sehr tiefes Signal oder einen leisen Dauerton, damit Aktivlautsprecher bei geringer Lautstärke nicht in den Standby gehen,
egal ob bei Musik, Spielen, Videos oder in ruhigen Pausen.

## Warum es das gibt

Ich habe ein Teufel C200 am PC und hatte jahrelang dasselbe Problem, unter Windows und unter Linux:
Ich höre eher leise. Die Energiesparfunktion hält das für Stille und schaltet das System ständig ab,
bei Musik genauso wie beim Spielen oder bei allem anderen, was gerade leise läuft.
Eine Einstellung, um das abzuschalten, habe ich nicht gefunden. Deshalb dieses Programm.

### Diese Einstellung funktioniert bei mir

Nach vielen, vielen Tests bleibt mein Teufel C200 (per USB angeschlossen, Windows 11) damit wach:

| Einstellung | Wert |
|---|---|
| Frequenz | 40 Hz |
| Pegel | 25 % |
| Abstand | alle 5 Minuten ein Signal von 5 Sekunden |
| Windows-Lautstärke | 100 % |

Das Signal höre ich dabei nicht. Frequenz, Pegel und Abstand sind deshalb der Standard, einzustellen ist nur die
Windows-Lautstärke. Ein leiser Dauerton hat bei mir nicht gereicht, weder mit 20 bis 40 Hz bei 2 bis 5 % noch mit 200 Hz bei 1 %.

## Auch andere Lautsprecher sind betroffen

Über Lautsprecher, die von selbst in den Standby gehen, klagen auch Besitzer von:

- Logitech Z407 ([PC Gamer](https://www.pcgamer.com/hardware/speakers/my-speakers-automatically-go-into-standby-mode-and-its-driving-me-mad))
- Creative T40 und T50 ([TechPowerUp](https://www.techpowerup.com/forums/threads/creative-t40-and-t50-series-auto-off-fix.301697/))
- KRK Rokit ([kuLLe's Tech Tips](https://janeisklar.net/2018/10/03/rokit-krk-auto-standby-deactivation-with-software/))
- Focal Alpha 50 ([KVR Audio](https://www.kvraudio.com/forum/viewtopic.php?p=6926898))
- Razer Nommo V2 X ([Razer Insider](https://insider.razer.com/audio-10/how-to-make-sure-the-razer-nommo-v2-x-stay-on-when-they-are-wired-in-no-sleep-mode-60771))
- und viele mehr

audio-keepawake kann das verhindern, wenn der Lautsprecher auf fehlendes oder zu leises Signal reagiert.
Mit diesen Modellen habe ich es nicht selbst getestet, Rückmeldungen sind willkommen.

### Warum schalten sich Lautsprecher überhaupt ab?

In der EU ist das weitgehend vorgeschrieben. Nach der
[Verordnung (EU) 2023/826](https://eur-lex.europa.eu/eli/reg/2023/826/oj/deu), wie schon nach der älteren
Verordnung 1275/2008, müssen Geräte wie Lautsprecher bei Nichtgebrauch in der Regel von selbst in einen
Sparzustand wechseln, nach der aktuellen Fassung spätestens nach 20 Minuten, und das muss ab Werk eingeschaltet sein. Hersteller dürfen eine Möglichkeit zum Abschalten
der Funktion anbieten, müssen es aber nicht.

### In English

audio-keepawake plays a short, very low-pitched signal every few minutes (or a quiet continuous tone) to stop powered speakers from going into auto standby or turning off at
low volume, whether you are listening to music, gaming or watching videos. It runs on Windows, macOS and Linux and may
help with speakers such as the Teufel C200, Logitech Z407, Creative T40/T50, KRK Rokit, Focal Alpha 50,
Razer Nommo V2 X and many more.

## Kommandozeile und Fenster

- **`audio-keepawake`** ist das eigentliche Programm für die Kommandozeile. Es spielt den Ton und reicht allein völlig aus.
- **`audio-keepawake-gui`** ist ein optionales Fenster dazu. Es steuert nur das Kommandozeilenprogramm und
  braucht es deshalb im selben Ordner.

Beide nutzen dieselbe Konfiguration und lassen sich abwechselnd verwenden. Wer kein Fenster möchte,
löscht `audio-keepawake-gui` einfach.

## Download

Fertige Programme gibt es unter [Releases](https://github.com/weschkalnies/audio-keepawake/releases):

- Windows: `audio-keepawake-windows-x86_64.zip`
- macOS ab 14.2: `audio-keepawake-macos-apple-silicon.tar.gz`, für Macs mit Intel-Prozessor `audio-keepawake-macos-intel.tar.gz`
- Linux: `audio-keepawake-linux-x86_64.tar.gz`

Jedes Paket enthält beide Programme. Entpacken und entweder `audio-keepawake` im Terminal oder
`audio-keepawake-gui` per Doppelklick starten. Die Programme sind nicht signiert, deshalb warnen Windows und macOS beim ersten Start.
Unter Windows geht es über "Weitere Informationen" und "Trotzdem ausführen" weiter,
unter macOS über Systemeinstellungen, "Datenschutz & Sicherheit", "Dennoch öffnen". Für das Fenster müssen dort beide Programme freigegeben werden,
dazu `audio-keepawake` einmal selbst starten.

## Läuft es bei dir unter macOS?

Ich kann es unter macOS nicht selbst testen. Der automatische Build läuft durch, aber ob der Ton
wirklich ankommt und die Lautsprecher wach bleiben, weiß ich nicht. Über eine kurze Rückmeldung als
[Issue](https://github.com/weschkalnies/audio-keepawake/issues) würde ich mich freuen, auch wenn alles klappt.
Hilfreich sind macOS-Version, Lautsprecher und die Werte für Frequenz, Pegel und Abstand.

Auch Erfahrungen mit anderen Lautsprechern unter Windows und Linux sind willkommen.

## Fenster (optional)

`audio-keepawake-gui` zeigt, ob der Ton läuft, und schaltet ihn ein und aus. Gerät, Frequenz, Pegel und Abstand lassen sich
im laufenden Betrieb ändern und werden dabei gespeichert. "Ton bei Anmeldung starten" schaltet den Autostart um.

Solange das Programm läuft, zeigt ein Symbol im Infobereich (Systray) den Zustand: grün = eingeschaltet,
grau = aus, orange = eingeschaltet, aber gerade kein Ton möglich. Ein Klick darauf zeigt oder versteckt das Fenster,
das Menü schaltet den Ton um und beendet alles.

Was beim Schließen und Minimieren passiert, ist einstellbar:

| | Auswahl |
|---|---|
| Schließen | im Infobereich weiterlaufen (Standard), beenden und Ton weiterlaufen lassen, beenden und Ton ausschalten |
| Minimieren | Ton läuft weiter (Standard), in den Infobereich, Ton ausschalten |

Der Ton braucht das Fenster nicht: Mit "Ton bei Anmeldung starten" läuft nur das kleine Kommandozeilenprogramm
mit wenigen MB Arbeitsspeicher. Wer das Symbol nach jeder Anmeldung sehen möchte, schaltet zusätzlich
"Symbol bei Anmeldung anzeigen" ein. Unter Linux wird das Fenster dabei erst beim Öffnen geladen, danach
belegt es rund 100 MB, bis es beendet wird. Zum Speichersparen den Haken weglassen und beim
Schließen "Beenden, Ton läuft weiter" wählen.

Der Regler für die Frequenz geht bis 40 Hz, höhere Töne lassen sich über die Kommandozeile oder die
Konfigurationsdatei einstellen.

Unter Linux braucht das Symbol einen Desktop mit Infobereich, KDE hat ihn von Haus aus, GNOME nur mit der Erweiterung
"AppIndicator". Unter Wayland läuft das Fenster über XWayland. Fehlt eines davon, verhält es sich wie ein normales
Fenster ohne Symbol.

## Kommandozeile

    audio-keepawake list                  Ausgabegeräte anzeigen
    audio-keepawake                       Standardgerät wach halten
    audio-keepawake -d C-Media            bestimmtes Gerät (Teil von Name oder ID)
    audio-keepawake -f 30 -a 20 -i 10     alle 10 Minuten ein Signal mit 30 Hz bei 20 % Pegel
    audio-keepawake -f 25 -a 3 -i 0       Dauerton mit 25 Hz bei 3 % Pegel
    audio-keepawake save -d C-Media -i 10         Werte dauerhaft speichern
    audio-keepawake config                        Dateipfad und geltende Werte anzeigen

Ohne Konfiguration kommt alle 5 Minuten für 5 Sekunden ein Signal mit 40 Hz bei 25 %, das erste sofort. Beenden mit Strg+C.

## Autostart

    audio-keepawake autostart on -d C-Media    Werte speichern, bei jeder Anmeldung starten
    audio-keepawake autostart status           Zustand anzeigen
    audio-keepawake autostart off              Autostart entfernen und Programm beenden

Das Programm läuft sofort und nach jeder Anmeldung im Hintergrund, Administratorrechte sind nicht nötig.
Die Programmdatei vorher an einen festen Ort legen. Wird sie verschoben, `autostart on` erneut ausführen
oder die Haken im Fenster neu setzen.
Läuft das Programm schon, wird es dabei neu gestartet.

- Linux: systemd-User-Dienst `audio-keepawake.service`
- macOS: LaunchAgent in `~/Library/LaunchAgents`
- Windows: Registry-Eintrag unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`

## Konfiguration

`audio-keepawake save` legt die Datei an, danach lässt sie sich auch von Hand ändern:

- Linux: `~/.config/audio-keepawake/config.toml`
- Windows: `%APPDATA%\audio-keepawake\config.toml`
- macOS: `~/Library/Application Support/audio-keepawake/config.toml`

Das Fenster merkt sich sein Verhalten beim Schließen und Minimieren daneben in `window.toml`.

Optionen auf der Kommandozeile haben beim Start Vorrang. Wird die Datei geändert, während das Programm läuft,
gelten sofort alle Werte aus der Datei, ein Neustart ist nicht nötig.

## Grenzen

| Frequenz | Kurze Signale | Dauerton |
|---|---|---|
| 10 bis 40 Hz | 30 % | 5 % |
| über 40 bis 20000 Hz | 1 % | 1 % |

Der Abstand geht von 1 bis 60 Minuten, im Fenster bis 15. 0 bedeutet Dauerton.

Andere Werte lehnt das Programm ab. Für Töne über 40 Hz deshalb auch `-a 1` angeben. Die Grenzen sind vorsichtig gewählt, aber keine Garantie:
Wie stark der Lautsprecher belastet wird, hängt auch von der Lautstärke am Verstärker ab.
Zwischen etwa 20 und 16000 Hz kann der Ton hörbar sein, sehr hohe Töne hören Kinder und Haustiere.

## Wenn der Lautsprecher trotzdem abschaltet

Zuerst den Abstand mit `-i` verkleinern, er muss kürzer sein als die Zeit bis zum Standby.
Dann `-a` in kleinen Schritten erhöhen. Ein leiser Dauerton reicht manchen Lautsprechern nicht.
Ist ein Brummen zu hören oder bewegt sich die Subwoofer-Membran sichtbar, wieder zurückgehen.
System- und Gerätelautstärke wirken auch auf den Ton, stummgeschaltet hilft er nicht.

## Bauen

    cargo build --release                   nur die Kommandozeile
    cargo build --release --features gui    zusätzlich das Fenster

Unter Linux werden die ALSA-Entwicklungsdateien benötigt (Debian/Ubuntu: `libasound2-dev`).

## Unterstützen

Wenn dir das Programm hilft: [Buy me a coffee](https://buymeacoffee.com/weschkalnies)

## Lizenz

[MIT](LICENSE)
