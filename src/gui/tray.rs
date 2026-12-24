//! Symbol im Infobereich. Es meldet nur Wünsche und zeigt den Zustand, die Arbeit macht das Fenster.

use std::sync::{Arc, Mutex};

use audio_keepawake::Result;
use audio_keepawake::control::State;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const ICON_SIZE: u32 = 64;

type Receiver = Box<dyn Fn(Command) + Send>;

/// Wer die Befehle gerade bekommt. Die Tray-Bibliothek lässt sich nur einmal darauf einrichten.
static RECEIVER: Mutex<Option<Receiver>> = Mutex::new(None);

pub fn on_command(receiver: impl Fn(Command) + Send + 'static) {
    *RECEIVER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(receiver));
}

fn send(command: Command) {
    if let Some(receiver) = &*RECEIVER.lock().unwrap_or_else(|e| e.into_inner()) {
        receiver(command);
    }
}

/// Die Tray-Bibliothek meldet unter Linux auch ohne Infobereich Erfolg.
#[cfg(target_os = "linux")]
fn check_available() -> Result<()> {
    let watcher = zbus::blocking::Proxy::new(
        &zbus::blocking::Connection::session()?,
        "org.kde.StatusNotifierWatcher",
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
    )?;
    if watcher.get_property("IsStatusNotifierHostRegistered")? {
        Ok(())
    } else {
        Err("Der Infobereich ist nicht bereit".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Show,
    /// Klick auf das Symbol: Fenster zeigen oder verstecken.
    Toggle,
    Power,
    Quit,
}

impl Command {
    const MENU: [Self; 3] = [Self::Show, Self::Power, Self::Quit];

    fn id(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Toggle => "toggle",
            Self::Power => "power",
            Self::Quit => "quit",
        }
    }
}

pub struct Tray {
    icon: TrayIcon,
    shown: State,
}

impl Tray {
    /// Schlägt fehl, wenn der Desktop keinen Infobereich hat.
    pub fn new() -> Result<Self> {
        #[cfg(target_os = "linux")]
        check_available()?;
        MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
            let command = Command::MENU.into_iter().find(|c| event.id == c.id());
            if let Some(command) = command {
                send(command);
            }
        })));
        TrayIconEvent::set_event_handler(Some(|event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                send(Command::Toggle);
            }
        }));
        let shown = State::Off;
        let icon = TrayIconBuilder::new()
            .with_id("audio-keepawake")
            .with_title("audio-keepawake")
            .with_tooltip(tooltip(&shown))
            .with_icon(icon(&shown)?)
            .with_menu(Box::new(menu(&shown)?))
            .with_menu_on_left_click(false)
            .build()?;
        // macOS zeigt den Titel als Text neben dem Symbol, das wäre dort doppelt.
        #[cfg(target_os = "macos")]
        icon.set_title(None::<&str>);
        Ok(Self { icon, shown })
    }

    pub fn update(&mut self, state: &State) -> Result<()> {
        if *state == self.shown {
            return Ok(());
        }
        self.icon.set_icon(Some(icon(state)?))?;
        self.icon.set_tooltip(Some(tooltip(state)))?;
        self.icon.set_menu(Some(Box::new(menu(state)?)));
        self.shown = state.clone();
        Ok(())
    }
}

fn tooltip(state: &State) -> String {
    match state {
        State::Off => "Ton aus".into(),
        State::Active(text) => format!("Ton läuft: {text}"),
        State::Waiting(text) => format!("Kein Ton: {text}"),
    }
}

fn menu(state: &State) -> Result<Menu> {
    let power = if *state == State::Off {
        "Ton einschalten"
    } else {
        "Ton ausschalten"
    };
    let item = |command: Command, text| MenuItem::with_id(command.id(), text, true, None);
    let menu = Menu::new();
    menu.append(&item(Command::Show, "Fenster öffnen"))?;
    menu.append(&item(Command::Power, power))?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&item(Command::Quit, "Ton ausschalten und beenden"))?;
    Ok(menu)
}

fn icon(state: &State) -> Result<Icon> {
    Ok(Icon::from_rgba(
        picture(ICON_SIZE, color(state)),
        ICON_SIZE,
        ICON_SIZE,
    )?)
}

pub fn color(state: &State) -> [u8; 3] {
    match state {
        State::Off => [128, 128, 128],
        State::Active(_) => [46, 160, 67],
        State::Waiting(_) => [217, 119, 6],
    }
}

/// Weiße Welle auf farbigem Kreis als RGBA.
pub fn picture(size: u32, color: [u8; 3]) -> Vec<u8> {
    const SAMPLES: u32 = 4;
    let inside = |x: f32, y: f32| x.hypot(y) <= 0.96;
    let wave = |x: f32, y: f32| {
        let slope = 0.38 * 4.5 * (x * 4.5).cos();
        // Senkrechter Abstand durch die Steigung geteilt ergibt eine gleichmäßig dicke Linie.
        x.abs() <= 0.68 && (y + 0.38 * (x * 4.5).sin()).abs() / slope.hypot(1.0) <= 0.1
    };
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for row in 0..size {
        for column in 0..size {
            let (mut covered, mut white) = (0, 0);
            for sample in 0..SAMPLES * SAMPLES {
                let at = |pixel: u32, part: u32| {
                    let position = pixel as f32 + (part as f32 + 0.5) / SAMPLES as f32;
                    position / size as f32 * 2.0 - 1.0
                };
                let (x, y) = (at(column, sample % SAMPLES), at(row, sample / SAMPLES));
                if inside(x, y) {
                    covered += 1;
                    white += u32::from(wave(x, y));
                }
            }
            for channel in color {
                let channel = u32::from(channel);
                let mixed = (channel * (covered - white) + 255 * white) / covered.max(1);
                pixels.push(mixed as u8);
            }
            pixels.push((covered * 255 / (SAMPLES * SAMPLES)) as u8);
        }
    }
    pixels
}
