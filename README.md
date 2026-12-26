<img src="assets/icon.svg" width="96" height="96" alt="">

# audio-keepawake

Plays a short, very low-pitched signal every few minutes, or a quiet continuous tone, to keep powered speakers
from going into standby at low volume, whether you are listening to music, gaming, watching videos or in a quiet moment in between.
It runs on Windows, macOS and Linux.

## Why it exists

I use a Teufel C200 with my PC and had the same problem for years, on both Windows and Linux:
I tend to listen at low volume. The energy-saving function mistakes this for silence and keeps switching the system off,
during music as well as games or anything else that is playing quietly.
I have not found a setting to disable it, so I wrote this program.

### Settings that work with my Teufel C200

After a great deal of testing, these settings keep my Teufel C200 awake (connected via USB, Windows 11):

| Setting | Value |
|---|---|
| Frequency | 40 Hz |
| Level | 25 % |
| Interval | one 5-second signal every 5 minutes |
| Windows volume | 100 % |

They will very likely work with other Teufel C200 systems too, but I can only vouch for my own.

I cannot hear the signal. Frequency, level and interval are therefore the defaults, and only the
Windows volume needs to be set. A quiet continuous tone was not enough on my system, neither at 20 to 40 Hz with a level of 2 to 5 % nor at 200 Hz with 1 %.

## Other speakers are affected too

Owners of these models also report speakers that go into standby on their own:

- Logitech Z407 ([PC Gamer](https://www.pcgamer.com/hardware/speakers/my-speakers-automatically-go-into-standby-mode-and-its-driving-me-mad))
- Creative T40 and T50 ([TechPowerUp](https://www.techpowerup.com/forums/threads/creative-t40-and-t50-series-auto-off-fix.301697/))
- KRK Rokit ([kuLLe's Tech Tips](https://janeisklar.net/2018/10/03/rokit-krk-auto-standby-deactivation-with-software/))
- Focal Alpha 50 ([KVR Audio](https://www.kvraudio.com/forum/viewtopic.php?p=6926898))
- Razer Nommo V2 X ([Razer Insider](https://insider.razer.com/audio-10/how-to-make-sure-the-razer-nommo-v2-x-stay-on-when-they-are-wired-in-no-sleep-mode-60771))
- and many more

audio-keepawake can prevent this if the speaker reacts to a missing or very quiet signal.
I have not tested these models myself. Feedback is welcome.

### Why do speakers switch themselves off?

In the EU, this is largely required by law. Under
[Regulation (EU) 2023/826](https://eur-lex.europa.eu/eli/reg/2023/826/oj/eng), as under the earlier
Regulation 1275/2008, devices such as speakers must generally switch to a low-power state on their own when not in use.
The current version requires this after 20 minutes at the latest, and the function must be enabled by default.
Manufacturers may offer a way to disable it, but they are not obliged to.

## Command line and window

- **`audio-keepawake`** is the actual program, for the command line. It plays the tone and is all you need.
- **`audio-keepawake-gui`** is an optional window. It only controls the command-line program and
  therefore needs it in the same folder.

Both use the same configuration and can be used interchangeably. If you do not want the window,
simply delete `audio-keepawake-gui`.

The window and the program's messages are currently in German. This page quotes the German labels with a translation.

## Download

Prebuilt programs are available under [Releases](https://github.com/weschkalnies/audio-keepawake/releases):

- Windows: `audio-keepawake-windows-x86_64.zip`
- macOS 14.2 or later: `audio-keepawake-macos-apple-silicon.tar.gz`, or `audio-keepawake-macos-intel.tar.gz` for Macs with an Intel processor
- Linux: `audio-keepawake-linux-x86_64.tar.gz`

Each package contains both programs. Extract it, then either run `audio-keepawake` in a terminal or
double-click `audio-keepawake-gui`. The programs are not signed, so Windows and macOS show a warning on first launch.
On Windows, continue with "More info" and "Run anyway".
On macOS, go to System Settings, "Privacy & Security", "Open Anyway". The window requires both programs to be allowed there,
so start `audio-keepawake` once on its own as well.

## Does it work for you on macOS?

I cannot test macOS myself. The automated build succeeds, but I do not know whether the tone
actually reaches the speakers and keeps them awake. I would appreciate a short report as an
[issue](https://github.com/weschkalnies/audio-keepawake/issues), even if everything works.
Please include your macOS version, your speakers and the values for frequency, level and interval.

Reports about other speakers on Windows and Linux are welcome too.

## Window (optional)

`audio-keepawake-gui` shows whether the tone is running and switches it on and off. Device, frequency, level and interval can
be changed while it is running and are saved as you change them. "Ton bei Anmeldung starten" (start tone at login) toggles autostart.

While the program is running, an icon in the system tray shows its state: green = on,
grey = off, orange = on, but no tone can be played at the moment. Clicking it shows or hides the window.
Its menu switches the tone on or off and quits everything.

You can choose what happens when the window is closed or minimised:

| | Options |
|---|---|
| Close | keep running in the system tray (default), quit and keep the tone running, quit and switch the tone off |
| Minimise | tone keeps running (default), minimise to the system tray, switch the tone off |

The tone does not need the window: with "Ton bei Anmeldung starten" (start tone at login), only the small command-line program runs,
using a few MB of memory. To see the icon after every login, also enable
"Symbol bei Anmeldung anzeigen" (show icon at login). On Linux, the window is then loaded only when you first open it and
uses about 100 MB from that point until you quit it. To save memory, leave this option off and choose
"Beenden, Ton läuft weiter" (quit, tone keeps running) for closing.

The frequency slider goes up to 40 Hz. Higher tones can be set on the command line or in the
configuration file.

On Linux, the icon requires a desktop with a system tray. KDE has one built in, GNOME needs the
"AppIndicator" extension. On Wayland, the window runs through XWayland. If either is missing, it behaves like a normal
window without an icon.

## Command line

    audio-keepawake list                  show output devices
    audio-keepawake                       keep the default device awake
    audio-keepawake -d C-Media            use a specific device (part of its name or ID)
    audio-keepawake -f 30 -a 20 -i 10     a 30 Hz signal at 20 % level every 10 minutes
    audio-keepawake -f 25 -a 3 -i 0       continuous 25 Hz tone at 3 % level
    audio-keepawake save -d C-Media -i 10         save values permanently
    audio-keepawake config                        show the file path and current values

Without a configuration, a 5-second signal at 40 Hz and 25 % is played every 5 minutes, starting immediately. Press Ctrl+C to quit.

## Autostart

    audio-keepawake autostart on -d C-Media    save values, start at every login
    audio-keepawake autostart status           show the current state
    audio-keepawake autostart off              remove autostart and stop the program

The program runs in the background immediately and after every login. Administrator rights are not required.
Put the program file in a permanent location first. If you move it, run `autostart on` again
or set the checkboxes in the window again.
If the program is already running, it is restarted.

- Linux: systemd user service `audio-keepawake.service`
- macOS: LaunchAgent in `~/Library/LaunchAgents`
- Windows: registry entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`

## Configuration

`audio-keepawake save` creates the file, which can then also be edited by hand:

- Linux: `~/.config/audio-keepawake/config.toml`
- Windows: `%APPDATA%\audio-keepawake\config.toml`
- macOS: `~/Library/Application Support/audio-keepawake/config.toml`

The window stores its close and minimise behaviour next to it in `window.toml`.

Command-line options take precedence at startup. If the file is changed while the program is running,
all values from the file take effect immediately, without a restart.

## Limits

| Frequency | Short signals | Continuous tone |
|---|---|---|
| 10 to 40 Hz | 30 % | 5 % |
| above 40 to 20000 Hz | 1 % | 1 % |

The interval can be set from 1 to 60 minutes, or up to 15 in the window. 0 means a continuous tone.

The program rejects any other values, so for tones above 40 Hz also specify `-a 1`. The limits are chosen conservatively but are not a guarantee:
the load on the speaker also depends on the amplifier volume.
Between about 20 and 16000 Hz the tone may be audible. Children and pets can hear very high tones.

## If the speaker still switches off

First, reduce the interval with `-i`. It must be shorter than the time until standby.
Then increase `-a` in small steps. A quiet continuous tone is not enough for some speakers.
If you hear a hum or see the subwoofer cone move, reduce the level again.
System and device volume also affect the tone, and it has no effect when muted.

## Building

    cargo build --release                   command line only
    cargo build --release --features gui    also build the window

On Linux, the ALSA development files are required (Debian/Ubuntu: `libasound2-dev`).

## Support

If you find this program useful: [Buy me a coffee](https://buymeacoffee.com/weschkalnies)

## License

[MIT](LICENSE)
