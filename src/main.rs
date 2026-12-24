mod autostart;
mod config;
mod signal;

use std::fs::{File, TryLockError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use config::Settings;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    Device, DeviceId, Error, ErrorKind, FromSample, Host, I24, SampleFormat, SizedSample, Stream,
    StreamConfig,
};
use signal::Tone;

const FADE_SECONDS: f64 = 0.5;
const RETRY: Duration = Duration::from_secs(3);
const CHECK: Duration = Duration::from_secs(2);

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Hält Aktivlautsprecher mit einem unhörbar tiefen Ton wach.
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

    /// Pegel in Prozent, höchstens 5 bis 40 Hz, darüber höchstens 1
    #[arg(short, long, global = true)]
    amplitude: Option<f64>,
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
        settings.check()?;
        Ok(settings)
    }

    fn has_options(&self) -> bool {
        self.device.is_some() || self.frequency.is_some() || self.amplitude.is_some()
    }
}

enum Event {
    Quit,
    Lost(Error),
}

/// Unter Linux direkt über PulseAudio/PipeWire, damit die Geräte ihre normalen Namen haben.
fn audio_host() -> Host {
    #[cfg(target_os = "linux")]
    if let Ok(host) = cpal::host_from_id(cpal::HostId::PulseAudio) {
        return host;
    }
    cpal::default_host()
}

fn device_name(device: &Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "unbekannt".into())
}

fn find_device(host: &Host, wanted: &str) -> Result<Device> {
    if wanted.is_empty() {
        return host
            .default_output_device()
            .ok_or_else(|| "kein Standard-Ausgabegerät vorhanden".into());
    }
    let needle = wanted.to_lowercase();
    host.output_devices()?
        .find(|d| {
            device_name(d).to_lowercase().contains(&needle)
                || d.id()
                    .is_ok_and(|id| id.to_string().to_lowercase().contains(&needle))
        })
        .ok_or_else(|| format!("Gerät \"{wanted}\" nicht gefunden").into())
}

fn list() -> Result<()> {
    let host = audio_host();
    let default = host.default_output_device().and_then(|d| d.id().ok());
    for device in host.output_devices()? {
        let id = device.id()?;
        let mark = if Some(&id) == default.as_ref() {
            "*"
        } else {
            " "
        };
        println!("{mark} {}\n    {id}", device_name(&device));
    }
    Ok(())
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut tone: Tone,
    stopping: Arc<AtomicBool>,
    events: mpsc::Sender<Event>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let stop = stopping.load(Ordering::Relaxed);
            for frame in data.chunks_mut(channels) {
                frame.fill(T::from_sample(tone.next(stop)));
            }
        },
        move |error: Error| match error.kind() {
            ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {}
            _ => {
                let _ = events.send(Event::Lost(error));
            }
        },
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

fn start(
    settings: &Settings,
    host: &Host,
    stopping: &Arc<AtomicBool>,
    events: &mpsc::Sender<Event>,
) -> Result<(Stream, DeviceId)> {
    let device = find_device(host, &settings.device)?;
    let id = device.id()?;
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    // Nahe der halben Abtastrate entstünden hörbare Störtöne.
    if settings.frequency > f64::from(config.sample_rate) * 0.46 {
        return Err(format!(
            "{} Hz ist zu hoch für dieses Gerät ({} Hz Abtastrate)",
            settings.frequency, config.sample_rate
        )
        .into());
    }
    let tone = Tone::new(
        settings.frequency,
        settings.amplitude / 100.0,
        config.sample_rate,
        FADE_SECONDS,
    );
    let (stop, tx) = (stopping.clone(), events.clone());
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, tone, stop, tx),
        SampleFormat::F64 => build::<f64>(&device, config, tone, stop, tx),
        SampleFormat::I16 => build::<i16>(&device, config, tone, stop, tx),
        SampleFormat::I24 => build::<I24>(&device, config, tone, stop, tx),
        SampleFormat::I32 => build::<i32>(&device, config, tone, stop, tx),
        SampleFormat::U8 => build::<u8>(&device, config, tone, stop, tx),
        other => Err(format!("Sampleformat {other} wird nicht unterstützt").into()),
    }?;
    println!(
        "Aktiv: {}, {} Hz, {} %",
        device_name(&device),
        settings.frequency,
        settings.amplitude
    );
    Ok((stream, id))
}

/// Wartet, bis das Programm enden soll (true) oder der Stream neu aufgebaut werden muss (false).
/// PulseAudio/PipeWire verschiebt Streams beim Abziehen eines Geräts stillschweigend auf ein
/// anderes, deshalb wird das Zielgerät regelmäßig selbst geprüft.
fn watch(
    settings: &Settings,
    host: &Host,
    current: &DeviceId,
    events: &mpsc::Receiver<Event>,
) -> bool {
    loop {
        match events.recv_timeout(CHECK) {
            Ok(Event::Quit) => return true,
            Ok(Event::Lost(error)) => {
                eprintln!("Verbindung verloren: {error}");
                return false;
            }
            Err(_) => {
                let target = find_device(host, &settings.device).and_then(|d| Ok(d.id()?));
                if !target.is_ok_and(|id| id == *current) {
                    println!("Ausgabegerät hat sich geändert.");
                    return false;
                }
            }
        }
    }
}

/// Verhindert, dass sich die Töne mehrerer Instanzen über den erlaubten Pegel hinaus addieren.
/// Die Sperre gilt, solange die zurückgegebene Datei offen ist.
fn lock() -> Result<File> {
    let path = config::path()?.with_file_name("running.lock");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let file = File::create(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err("audio-keepawake läuft bereits".into()),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

fn run(settings: &Settings) -> Result<()> {
    let _lock = lock()?;
    let (tx, rx) = mpsc::channel();
    let stopping = Arc::new(AtomicBool::new(false));
    let quit = tx.clone();
    ctrlc::set_handler(move || {
        let _ = quit.send(Event::Quit);
    })?;

    let mut last_error = String::new();
    loop {
        // Host jedes Mal neu öffnen, damit auch ein Neustart des Audiodienstes überstanden wird.
        let host = audio_host();
        match start(settings, &host, &stopping, &tx) {
            Ok((stream, id)) => {
                last_error.clear();
                if watch(settings, &host, &id, &rx) {
                    stopping.store(true, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_secs_f64(FADE_SECONDS + 0.2));
                    return Ok(());
                }
                drop(stream);
            }
            Err(error) => {
                let text = error.to_string();
                if text != last_error {
                    eprintln!("{text}. Neuer Versuch alle {} s.", RETRY.as_secs());
                    last_error = text;
                }
            }
        }
        // Folgefehler des alten Streams verwerfen, auf Strg+C aber sofort reagieren.
        let deadline = Instant::now() + RETRY;
        while let Some(rest) = deadline.checked_duration_since(Instant::now()) {
            if let Ok(Event::Quit) = rx.recv_timeout(rest) {
                return Ok(());
            }
        }
    }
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
    Ok(())
}

fn autostart(cli: &Cli, action: Action) -> Result<()> {
    match action {
        Action::On => {
            let settings = cli.settings()?;
            if cli.has_options() {
                save(&settings)?;
            }
            autostart::enable()?;
            println!("Autostart ist an, das Programm läuft jetzt im Hintergrund.");
            println!("Programmdatei: {}", std::env::current_exe()?.display());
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
        Some(Command::Autostart { action }) => autostart(&cli, action),
        #[cfg(windows)]
        Some(Command::Background) => autostart::start_hidden(),
        None => cli.settings().and_then(|s| run(&s)),
    };
    if let Err(error) = result {
        eprintln!("Fehler: {error}");
        std::process::exit(1);
    }
}
