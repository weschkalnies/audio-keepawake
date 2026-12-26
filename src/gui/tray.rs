//! Symbol im Infobereich. Es meldet nur Wünsche und zeigt den Zustand, die Arbeit macht das Fenster.

use std::sync::{Arc, Mutex};

use audio_keepawake::Result;
use audio_keepawake::control::State;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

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
    let png: &[u8] = match state {
        State::Off => include_bytes!("../../assets/tray-off.png"),
        State::Active(_) => include_bytes!("../../assets/tray-on.png"),
        State::Waiting(_) => include_bytes!("../../assets/tray-waiting.png"),
    };
    let image = eframe::icon_data::from_png_bytes(png)?;
    Ok(Icon::from_rgba(image.rgba, image.width, image.height)?)
}

pub fn color(state: &State) -> [u8; 3] {
    match state {
        State::Off => [128, 128, 128],
        State::Active(_) => [46, 160, 67],
        State::Waiting(_) => [217, 119, 6],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_icons() {
        for state in [
            State::Off,
            State::Active(String::new()),
            State::Waiting(String::new()),
        ] {
            icon(&state).unwrap();
        }
    }
}
