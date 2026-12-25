//! Optionales Fenster. Den Ton spielt das Kommandozeilenprogramm im selben Ordner,
//! er kann deshalb nach dem Schließen weiterlaufen.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod behavior;
mod login;
mod tray;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use audio_keepawake::config::{
    self, BASS_LIMIT, MAX_FREQUENCY, MIN_AMPLITUDE, MIN_FREQUENCY, Settings,
};
use audio_keepawake::control::{self, State};
use audio_keepawake::engine::{Audio, DeviceInfo};
use audio_keepawake::{Result, autostart};
use behavior::{Behavior, OnClose, OnMinimize};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, Grid, Layout, RichText, Slider, ViewportCommand,
};
use tray::{Command, Tray};

const POLL: Duration = Duration::from_millis(500);
/// Geräte werden seltener abgefragt als der Zustand.
/// Bei der Anmeldung ist der Infobereich manchmal erst nach dem Programm bereit.
const TRAY_PATIENCE: Duration = Duration::from_secs(60);
const POLLS_PER_DEVICE_CHECK: u32 = 6;
/// Über 20 Minuten schalten viele Lautsprecher schon ab, mehr geht nur über die Datei.
const SLIDER_INTERVAL: u32 = 15;

const LINKS: [(&str, &str); 3] = [
    ("Webseite", "https://www.weschkalnies.de"),
    ("GitHub", "https://github.com/weschkalnies"),
    ("Buy me a coffee", "https://buymeacoffee.com/weschkalnies"),
];

enum Message {
    State(std::result::Result<State, String>),
    Devices(std::result::Result<Vec<DeviceInfo>, String>),
    Autostart(std::result::Result<bool, String>),
    TrayAtLogin(std::result::Result<bool, String>),
    /// Eine Aktion ist fertig, mit Fehlertext bei Misserfolg.
    Done(std::result::Result<(), String>),
    Tray(Command),
}

#[derive(Clone)]
struct Sender {
    messages: mpsc::Sender<Message>,
    context: egui::Context,
}

impl Sender {
    /// Liefert false, wenn das Fenster nicht mehr da ist.
    fn send(&self, message: Message) -> bool {
        let sent = self.messages.send(message).is_ok();
        self.context.request_repaint();
        sent
    }
}

fn text<T>(result: Result<T>) -> std::result::Result<T, String> {
    result.map_err(|error| error.to_string())
}

/// Fragt Zustand und Geräte außerhalb des Fensters ab, damit es nie hängt.
fn poll(sender: &Sender) {
    let mut audio = Audio::default();
    let mut round = 0;
    loop {
        if !sender.send(Message::State(text(control::state()))) {
            return;
        }
        if control::take_show_request() {
            sender.send(Message::Tray(Command::Show));
        }
        if round == 0 {
            sender.send(Message::Devices(text(audio.devices())));
        }
        round = (round + 1) % POLLS_PER_DEVICE_CHECK;
        std::thread::sleep(POLL);
    }
}

struct App {
    sender: Sender,
    messages: mpsc::Receiver<Message>,
    /// Werte der Regler, während des Ziehens noch nicht gespeichert.
    settings: Settings,
    /// Zuletzt gelesener oder geschriebener Stand der Datei.
    saved: Settings,
    config_error: Option<String>,
    state: State,
    devices: Vec<DeviceInfo>,
    device_error: Option<String>,
    autostart: bool,
    tray_at_login: bool,
    busy: bool,
    error: Option<String>,
    show_about: bool,
    behavior: Behavior,
    tray: Option<Tray>,
    /// Nach dem ersten Bild verstecken, vorher blendet eframe das Fenster von selbst ein.
    start_hidden: bool,
    visible: bool,
    minimized: bool,
    /// Beenden, sobald die laufende Aktion fertig und der Ton aus ist.
    quitting: bool,
    /// Das nächste Schließen nicht mehr abfangen.
    leaving: bool,
}

impl App {
    fn new(context: &egui::Context) -> Self {
        context.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(12.0, 10.0);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.spacing.interact_size.y = 28.0;
            style.spacing.slider_width = 230.0;
            for font in style.text_styles.values_mut() {
                font.size *= 1.12;
            }
        });
        let (tx, messages) = mpsc::channel();
        let sender = Sender {
            messages: tx,
            context: context.clone(),
        };
        let poller = sender.clone();
        std::thread::spawn(move || {
            poller.send(Message::Autostart(text(autostart::is_enabled())));
            poller.send(Message::TrayAtLogin(text(login::is_enabled())));
            poll(&poller);
        });
        let mut app = Self {
            sender,
            messages,
            settings: Settings::default(),
            saved: Settings::default(),
            config_error: None,
            state: State::Off,
            devices: Vec::new(),
            device_error: None,
            autostart: false,
            tray_at_login: false,
            busy: false,
            error: None,
            show_about: false,
            behavior: Behavior::default(),
            tray: None,
            start_hidden: false,
            visible: true,
            minimized: false,
            quitting: false,
            leaving: false,
        };
        app.reload();
        match Behavior::load() {
            Ok(behavior) => app.behavior = behavior,
            Err(error) => app.error = Some(error.to_string()),
        }
        app
    }

    /// Ohne Infobereich bleibt das Fenster ein normales Fenster.
    fn add_tray(&mut self) {
        match Tray::new() {
            Ok(tray) => self.use_tray(tray),
            Err(error) => eprintln!("Kein Symbol im Infobereich: {error}"),
        }
    }

    fn use_tray(&mut self, tray: Tray) {
        let sender = self.sender.clone();
        tray::on_command(move |command| {
            sender.send(Message::Tray(command));
        });
        self.tray = Some(tray);
    }

    /// Übernimmt Änderungen, die von Hand oder per Kommandozeile an der Datei gemacht wurden.
    fn reload(&mut self) {
        let loaded = config::path()
            .and_then(|path| Settings::load(&path))
            .and_then(|settings| settings.check().map(|()| settings));
        match loaded {
            Ok(settings) => {
                self.config_error = None;
                if settings != self.saved {
                    self.saved = settings.clone();
                    self.settings = settings;
                }
            }
            Err(error) => self.config_error = Some(error.to_string()),
        }
    }

    fn save(&mut self) {
        let max = self.settings.max_amplitude();
        self.settings.amplitude = self.settings.amplitude.min(max);
        let result = self
            .settings
            .check()
            .and_then(|()| self.settings.save(&config::path()?));
        match result {
            Ok(()) => {
                self.saved = self.settings.clone();
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn receive(&mut self, context: &egui::Context) {
        let dragging = context.input(|input| input.pointer.any_down());
        while let Ok(message) = self.messages.try_recv() {
            match message {
                Message::State(Ok(state)) => {
                    self.state = state;
                    if let Some(tray) = &mut self.tray
                        && let Err(error) = tray.update(&self.state)
                    {
                        self.error = Some(error.to_string());
                    }
                    if !dragging {
                        self.reload();
                    }
                }
                Message::Devices(Ok(devices)) => {
                    self.devices = devices;
                    self.device_error = None;
                }
                Message::Devices(Err(error)) => self.device_error = Some(error),
                Message::Autostart(Ok(enabled)) => self.autostart = enabled,
                Message::TrayAtLogin(Ok(enabled)) => self.tray_at_login = enabled,
                Message::Done(result) => {
                    self.busy = false;
                    self.error = result.err();
                    if self.quitting {
                        self.finish(context);
                    } else if self.error.is_some() {
                        self.show(context);
                    }
                }
                Message::Tray(command) => self.obey(command, context),
                Message::State(Err(error))
                | Message::Autostart(Err(error))
                | Message::TrayAtLogin(Err(error)) => {
                    self.error = Some(error);
                }
            }
        }
    }

    /// Führt eine Aktion im Hintergrund aus, bis dahin sind die Schalter gesperrt.
    fn act(&mut self, action: impl FnOnce() -> Result<()> + Send + 'static) {
        self.busy = true;
        self.error = None;
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = text(action());
            sender.send(Message::State(text(control::state())));
            sender.send(Message::Autostart(text(autostart::is_enabled())));
            sender.send(Message::TrayAtLogin(text(login::is_enabled())));
            sender.send(Message::Done(result));
        });
    }

    fn switch(&mut self) {
        if self.busy {
            return;
        }
        if self.state == State::Off {
            self.act(|| control::start(&control::sibling_program()?));
        } else {
            self.act(control::stop);
        }
    }

    /// Schaltet den Ton aus und beendet danach das Fenster samt Symbol.
    fn quit(&mut self, context: &egui::Context) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        self.hide(context);
        if !self.busy {
            self.act(control::stop);
        }
    }

    /// Eine Aktion ist fertig, während beendet wird.
    fn finish(&mut self, context: &egui::Context) {
        if self.error.is_some() {
            // Nicht verschwinden, solange der Ton gegen den Wunsch weiterläuft.
            self.quitting = false;
            self.show(context);
        } else if control::is_running().unwrap_or(false) {
            self.act(control::stop);
        } else {
            self.leave(context);
        }
    }

    fn leave(&mut self, context: &egui::Context) {
        self.leaving = true;
        context.send_viewport_cmd(ViewportCommand::Close);
    }

    fn hide(&mut self, context: &egui::Context) {
        self.visible = false;
        if self.minimized {
            // X11 behält ein minimiertes Fenster sonst in der Taskleiste.
            context.send_viewport_cmd(ViewportCommand::Minimized(false));
        }
        context.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn show(&mut self, context: &egui::Context) {
        self.visible = true;
        context.send_viewport_cmd(ViewportCommand::Visible(true));
        context.send_viewport_cmd(ViewportCommand::Minimized(false));
        context.send_viewport_cmd(ViewportCommand::Focus);
    }

    fn obey(&mut self, command: Command, context: &egui::Context) {
        match command {
            Command::Toggle if self.visible && !self.minimized => self.hide(context),
            Command::Show | Command::Toggle => self.show(context),
            Command::Power => self.switch(),
            Command::Quit => self.quit(context),
        }
    }

    fn follow_window(&mut self, context: &egui::Context) {
        let (close, minimized) = context.input(|input| {
            let window = input.viewport();
            (window.close_requested(), window.minimized.unwrap_or(false))
        });
        if close && !self.leaving {
            match self.behavior.on_close.effective(self.tray.is_some()) {
                OnClose::Tray => {
                    context.send_viewport_cmd(ViewportCommand::CancelClose);
                    self.hide(context);
                }
                OnClose::Keep => {}
                OnClose::Stop => {
                    context.send_viewport_cmd(ViewportCommand::CancelClose);
                    self.quit(context);
                }
            }
        }
        // Nur der Wechsel zählt, damit das Fenster nach dem Öffnen nicht gleich wieder verschwindet.
        let just_minimized = minimized && !self.minimized;
        self.minimized = minimized;
        if just_minimized && self.visible {
            match self.behavior.on_minimize.effective(self.tray.is_some()) {
                OnMinimize::Tray => self.hide(context),
                OnMinimize::Keep => {}
                OnMinimize::Stop if self.state != State::Off => self.switch(),
                OnMinimize::Stop => {}
            }
        }
    }

    fn power(&mut self, ui: &mut egui::Ui) {
        let (title, detail) = match &self.state {
            State::Off => ("Aus", None),
            State::Active(text) => ("Eingeschaltet", Some(text.clone())),
            State::Waiting(text) => ("Kein Ton", Some(text.clone())),
        };
        let [red, green, blue] = tray::color(&self.state);
        let color = Color32::from_rgb(red, green, blue);
        let off = self.state == State::Off;
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            ui.painter().circle_filled(area.center(), 6.0, color);
            ui.heading(title);
            // Vorläufig: Laufzeit zum Testen des Standbys.
            if !off && let Some(uptime) = control::uptime() {
                let seconds = uptime.as_secs();
                let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
                ui.label(format!("seit {hours} h {minutes} m {} s", seconds % 60));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if off { "Einschalten" } else { "Ausschalten" };
                let enabled = !self.busy && !(off && self.config_error.is_some());
                if ui.add_enabled(enabled, Button::new(label)).clicked() {
                    self.switch();
                }
            });
        });
        // Leere Zeile statt Lücke, damit die Regler beim Umschalten nicht springen.
        ui.add(egui::Label::new(detail.unwrap_or_default()).truncate());
    }

    fn device_name(&self) -> String {
        let wanted = self.settings.device.to_lowercase();
        if wanted.is_empty() {
            return "Standardgerät".into();
        }
        self.devices
            .iter()
            .find(|d| {
                d.name.to_lowercase().contains(&wanted) || d.id.to_lowercase().contains(&wanted)
            })
            .map_or_else(
                || format!("{} (nicht gefunden)", self.settings.device),
                |d| d.name.clone(),
            )
    }

    fn device_choice(&mut self, ui: &mut egui::Ui, label: egui::Id) {
        let mut choice = None;
        let combo = ComboBox::from_id_salt("device")
            .width(300.0)
            .truncate()
            .selected_text(self.device_name())
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(self.settings.device.is_empty(), "Standardgerät")
                    .clicked()
                {
                    choice = Some(String::new());
                }
                for device in &self.devices {
                    let selected = device.id == self.settings.device;
                    if ui.selectable_label(selected, &device.name).clicked() {
                        choice = Some(device.id.clone());
                    }
                }
            });
        combo.response.labelled_by(label);
        if let Some(device) = choice {
            self.settings.device = device;
            self.save();
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        Grid::new("settings").num_columns(2).show(ui, |ui| {
            let label = ui.label("Gerät");
            self.device_choice(ui, label.id);
            ui.end_row();

            // Höhere, hörbare Töne nur, wenn sie bewusst in der Datei eingestellt wurden.
            let wide = self.saved.frequency > BASS_LIMIT;
            let top = if wide { MAX_FREQUENCY } else { BASS_LIMIT };
            let label = ui.label("Frequenz");
            let frequency = ui.add(
                Slider::new(&mut self.settings.frequency, MIN_FREQUENCY..=top)
                    .logarithmic(wide)
                    .step_by(1.0)
                    .min_decimals(0)
                    .max_decimals(2)
                    .clamping(egui::SliderClamping::Edits)
                    .update_while_editing(false)
                    .suffix(" Hz"),
            );
            let frequency = frequency.labelled_by(label.id);
            ui.end_row();

            let label = ui.label("Pegel");
            let max = self.settings.max_amplitude();
            let amplitude = ui.add(
                Slider::new(&mut self.settings.amplitude, MIN_AMPLITUDE..=max)
                    .min_decimals(0)
                    .max_decimals(2)
                    .clamping(egui::SliderClamping::Edits)
                    .update_while_editing(false)
                    .suffix(" %"),
            );
            let amplitude = amplitude.labelled_by(label.id);
            ui.end_row();

            let label = ui.label("Abstand");
            let interval = ui.add(
                Slider::new(&mut self.settings.interval, 0..=SLIDER_INTERVAL)
                    .clamping(egui::SliderClamping::Edits)
                    .update_while_editing(false)
                    .custom_formatter(|minutes, _| match minutes as u32 {
                        0 => "Dauerton".into(),
                        minutes => format!("{minutes} min"),
                    })
                    .custom_parser(|text| match text.trim() {
                        "Dauerton" => Some(0.0),
                        text => text.trim_end_matches("min").trim().parse().ok(),
                    }),
            );
            let interval = interval.labelled_by(label.id);
            ui.end_row();

            // Erst beim Loslassen speichern, sonst würde der Ton ständig neu eingeblendet.
            let dragging = frequency.dragged() || amplitude.dragged() || interval.dragged();
            if !dragging && self.settings != self.saved {
                self.save();
            }
        });
    }

    fn behavior_choice(&mut self, ui: &mut egui::Ui) {
        let before = self.behavior;
        let tray = self.tray.is_some();
        Grid::new("behavior").num_columns(2).show(ui, |ui| {
            let label = ui.label("Beim Schließen");
            let current = &mut self.behavior.on_close;
            let combo = ComboBox::from_id_salt("close")
                .width(300.0)
                .selected_text(current.effective(tray).label())
                .show_ui(ui, |ui| {
                    for choice in OnClose::ALL {
                        if tray || choice != OnClose::Tray {
                            ui.selectable_value(current, choice, choice.label());
                        }
                    }
                });
            combo.response.labelled_by(label.id);
            ui.end_row();

            let label = ui.label("Beim Minimieren");
            let current = &mut self.behavior.on_minimize;
            let combo = ComboBox::from_id_salt("minimize")
                .width(300.0)
                .selected_text(current.effective(tray).label())
                .show_ui(ui, |ui| {
                    for choice in OnMinimize::ALL {
                        if tray || choice != OnMinimize::Tray {
                            ui.selectable_value(current, choice, choice.label());
                        }
                    }
                });
            combo.response.labelled_by(label.id);
            ui.end_row();
        });
        if self.behavior != before
            && let Err(error) = self.behavior.save()
        {
            self.error = Some(error.to_string());
        }
    }

    fn about(&mut self, context: &egui::Context) {
        if !self.show_about {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("about")).show(context, |ui| {
            ui.set_width(260.0);
            ui.heading("audio-keepawake");
            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
            ui.label("Nick Weschkalnies");
            for (name, address) in LINKS {
                ui.hyperlink_to(name, address).on_hover_text(address);
            }
            ui.add_space(6.0);
            ui.button("Schließen").clicked()
        });
        if modal.inner || modal.should_close() {
            self.show_about = false;
        }
    }
}

impl eframe::App for App {
    /// Läuft auch, während das Fenster versteckt ist.
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.follow_window(context);
        self.receive(context);
        if std::mem::take(&mut self.start_hidden) {
            self.hide(context);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(20.0))
            .show(ui, |ui| {
                self.power(ui);
                ui.separator();
                ui.add_enabled_ui(self.config_error.is_none(), |ui| self.controls(ui));
                ui.separator();
                self.behavior_choice(ui);
                let mut wanted = self.autostart;
                let checkbox = egui::Checkbox::new(&mut wanted, "Ton bei Anmeldung starten");
                if ui.add_enabled(!self.busy, checkbox).changed() {
                    self.act(move || {
                        if wanted {
                            autostart::register(&control::sibling_program()?)
                        } else {
                            autostart::unregister()
                        }
                    });
                }
                ui.horizontal(|ui| {
                    let mut wanted = self.tray_at_login;
                    let checkbox =
                        egui::Checkbox::new(&mut wanted, "Symbol bei Anmeldung anzeigen");
                    if (self.tray.is_some() || self.tray_at_login)
                        && ui.add_enabled(!self.busy, checkbox).changed()
                    {
                        self.act(move || login::set(wanted));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Über").clicked() {
                            self.show_about = true;
                        }
                    });
                });
                let errors = [&self.config_error, &self.error, &self.device_error];
                for error in errors.into_iter().flatten() {
                    ui.label(RichText::new(error).color(ui.visuals().error_fg_color));
                }
            });
        self.about(ui.ctx());
    }
}

/// Wayland verrät Programmen weder das Minimieren, noch lassen sich Fenster dort verstecken.
/// Deshalb läuft das Fenster unter Linux über X11 beziehungsweise XWayland, wenn es da ist.
fn has_x11() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_some_and(|name| !name.is_empty())
}

/// Nur das Symbol, das Fenster lädt erst beim Öffnen und kostet bis dahin keinen Speicher.
/// Braucht einen Infobereich, der ohne Ereignisschleife auskommt, das ist nur unter Linux so.
/// Liefert das Symbol und einen möglichen Fehler fürs Fenster, oder None zum Beenden.
fn wait_in_tray() -> Option<(Tray, Option<String>)> {
    let deadline = Instant::now() + TRAY_PATIENCE;
    let mut tray = loop {
        match Tray::new() {
            Ok(tray) => break tray,
            // Ohne Symbol wäre das unsichtbare Programm nicht erreichbar.
            Err(error) if Instant::now() > deadline => {
                eprintln!("Kein Symbol im Infobereich: {error}");
                return None;
            }
            Err(_) => std::thread::sleep(Duration::from_secs(2)),
        }
    };
    let (sender, commands) = mpsc::channel();
    tray::on_command(move |command| {
        let _ = sender.send(command);
    });
    loop {
        let result = match commands.recv_timeout(POLL) {
            Ok(Command::Show | Command::Toggle) => return Some((tray, None)),
            Ok(Command::Power) => toggle_power(),
            Ok(Command::Quit) => match control::stop() {
                Ok(()) => return None,
                Err(error) => Err(error),
            },
            Err(_) if control::take_show_request() => return Some((tray, None)),
            Err(_) => Ok(()),
        };
        let updated = result
            .and_then(|()| control::state())
            .and_then(|state| tray.update(&state));
        if let Err(error) = updated {
            return Some((tray, Some(error.to_string())));
        }
    }
}

fn toggle_power() -> Result<()> {
    if control::is_running()? {
        control::stop()
    } else {
        control::start(&control::sibling_program()?)
    }
}

fn main() -> eframe::Result {
    let tray_only = std::env::args().any(|argument| argument == login::TRAY_ONLY);
    // Schlägt die Prüfung fehl, lieber ein Fenster zu viel als keines.
    let _claim = match control::claim_window(!tray_only) {
        Ok(Some(claim)) => Some(claim),
        Ok(None) => return Ok(()),
        Err(error) => {
            eprintln!("{error}");
            None
        }
    };
    let (tray, error) = if tray_only && cfg!(target_os = "linux") {
        match wait_in_tray() {
            Some((tray, error)) => (Some(tray), error),
            None => return Ok(()),
        }
    } else {
        (None, None)
    };
    let icon = egui::IconData {
        rgba: tray::picture(128, tray::color(&State::Active(String::new()))),
        width: 128,
        height: 128,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("audio-keepawake")
            .with_icon(icon)
            .with_inner_size([480.0, 500.0])
            .with_min_inner_size([480.0, 500.0]),
        #[cfg(target_os = "linux")]
        event_loop_builder: has_x11().then(|| -> eframe::EventLoopBuilderHook {
            Box::new(|builder| {
                use winit::platform::x11::EventLoopBuilderExtX11;
                builder.with_x11();
            })
        }),
        ..Default::default()
    };
    eframe::run_native(
        "audio-keepawake",
        options,
        Box::new(|creation| {
            let mut app = App::new(&creation.egui_ctx);
            // Ohne X11 käme ein verstecktes Fenster unter Linux nicht zuverlässig zurück.
            if let Some(tray) = tray {
                app.use_tray(tray);
            } else if has_x11() || !cfg!(target_os = "linux") {
                app.add_tray();
            }
            app.error = error.or(app.error);
            app.start_hidden = tray_only && !cfg!(target_os = "linux") && app.tray.is_some();
            Ok(Box::new(app))
        }),
    )
}
