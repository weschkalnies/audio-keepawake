use audio_keepawake::config::{self, Settings};
use audio_keepawake::{Result, autostart, engine};
use clap::{Parser, Subcommand, ValueEnum};

/// Hält Aktivlautsprecher mit kurzen, sehr tiefen Signalen oder einem leisen Dauerton wach.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Ausgabegerät: Teil des Namens oder der ID ("" = Standardgerät)
    #[arg(short, long, global = true)]
    device: Option<String>,

    /// Tonhöhe in Hz, 10 bis 20000
    #[arg(short, long, global = true)]
    frequency: Option<f64>,

    /// Pegel in Prozent, bis 40 Hz höchstens 30, als Dauerton 5, über 40 Hz höchstens 1
    #[arg(short, long, global = true)]
    amplitude: Option<f64>,

    /// Alle so viele Minuten ein kurzes Signal, höchstens 60, 0 = Dauerton
    #[arg(short, long, global = true)]
    interval: Option<u32>,
}

#[derive(Subcommand)]
enum Command {
    /// Ausgabegeräte anzeigen
    List,
    /// Angegebene Optionen dauerhaft in der Konfigurationsdatei speichern
    Save,
    /// Pfad der Konfigurationsdatei und geltende Werte anzeigen
    Config,
    /// Start bei der Anmeldung ein- oder ausschalten; bei "on" werden angegebene Optionen gespeichert
    Autostart { action: Action },
    /// Ohne Konsolenfenster im Hintergrund starten
    #[cfg(windows)]
    #[command(hide = true)]
    Background,
}

#[derive(Clone, Copy, ValueEnum)]
enum Action {
    On,
    Off,
    Status,
}

impl Cli {
    /// Gespeicherte Werte, überschrieben durch die Optionen der Kommandozeile.
    fn settings(&self) -> Result<Settings> {
        let mut settings = Settings::load(&config::path()?)?;
        if let Some(device) = &self.device {
            settings.device = device.trim().to_string();
        }
        settings.frequency = self.frequency.unwrap_or(settings.frequency);
        settings.amplitude = self.amplitude.unwrap_or(settings.amplitude);
        settings.interval = self.interval.unwrap_or(settings.interval);
        settings.check()?;
        Ok(settings)
    }

    fn has_options(&self) -> bool {
        self.device.is_some()
            || self.frequency.is_some()
            || self.amplitude.is_some()
            || self.interval.is_some()
    }
}

fn list() -> Result<()> {
    for device in engine::Audio::default().devices()? {
        let mark = if device.is_default { "*" } else { " " };
        println!("{mark} {}\n    {}", device.name, device.id);
    }
    Ok(())
}

fn save(settings: &Settings) -> Result<()> {
    let path = config::path()?;
    settings.save(&path)?;
    println!("Gespeichert: {}", path.display());
    Ok(())
}

fn show(settings: &Settings) -> Result<()> {
    let path = config::path()?;
    let note = if path.exists() {
        ""
    } else {
        " (noch nicht angelegt)"
    };
    let device = match settings.device.as_str() {
        "" => "Standardgerät",
        name => name,
    };
    println!("Datei:    {}{note}", path.display());
    println!("Gerät:    {device}");
    println!("Frequenz: {} Hz", settings.frequency);
    println!("Pegel:    {} %", settings.amplitude);
    println!("Abstand:  {}", settings.rhythm());
    Ok(())
}

fn set_autostart(cli: &Cli, action: Action) -> Result<()> {
    match action {
        Action::On => {
            let settings = cli.settings()?;
            if cli.has_options() {
                save(&settings)?;
            }
            let program = std::env::current_exe()?;
            autostart::enable(&program)?;
            println!("Autostart ist an, das Programm läuft jetzt im Hintergrund.");
            println!("Programmdatei: {}", program.display());
            println!("Wird sie verschoben, \"autostart on\" erneut ausführen.");
        }
        Action::Off => {
            autostart::disable()?;
            println!("Autostart ist aus.");
        }
        Action::Status => {
            let state = if autostart::is_enabled()? {
                "an"
            } else {
                "aus"
            };
            println!("Autostart ist {state}.");
        }
    }
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Command::List) => list(),
        Some(Command::Save) => cli.settings().and_then(|s| save(&s)),
        Some(Command::Config) => cli.settings().and_then(|s| show(&s)),
        Some(Command::Autostart { action }) => set_autostart(&cli, action),
        #[cfg(windows)]
        Some(Command::Background) => std::env::current_exe()
            .map_err(Into::into)
            .and_then(|program| audio_keepawake::control::start(&program)),
        None => cli.settings().and_then(engine::run),
    };
    if let Err(error) = result {
        eprintln!("Fehler: {error}");
        std::process::exit(1);
    }
}
