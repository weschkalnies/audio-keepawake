//! Spielt den Ton und hält ihn am Laufen, auch wenn Geräte oder Einstellungen wechseln.

use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    Device, DeviceId, Error, ErrorKind, FromSample, Host, I24, SampleFormat, SizedSample, Stream,
    StreamConfig,
};

use crate::config::{self, Settings};
use crate::control::{Running, State};
use crate::signal::{Target, Tone};
use crate::{Result, control};

const FADE_SECONDS: f64 = 0.5;
const RETRY: Duration = Duration::from_secs(3);
/// So oft wird nach einem Stoppwunsch und geänderten Einstellungen gesehen.
const TICK: Duration = Duration::from_millis(300);
const DEVICE_CHECK: Duration = Duration::from_secs(2);

enum Event {
    Quit,
    Lost(Error),
}

/// Warum ein laufender Stream nicht weiterläuft.
enum End {
    Quit,
    Lost,
    Changed,
}

pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// Unter Linux direkt über PulseAudio/PipeWire, damit die Geräte ihre normalen Namen haben.
fn audio_host() -> Host {
    #[cfg(target_os = "linux")]
    if let Ok(host) = cpal::host_from_id(cpal::HostId::PulseAudio) {
        return host;
    }
    cpal::default_host()
}

fn is_fallback(host: &Host) -> bool {
    #[cfg(target_os = "linux")]
    return host.id() != cpal::HostId::PulseAudio;
    #[cfg(not(target_os = "linux"))]
    {
        let _ = host;
        false
    }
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

/// Verbindung zum Audiosystem, die so lange wie möglich wiederverwendet wird.
/// Unter Linux bleibt jede neu geöffnete bis zum Programmende bestehen, und PipeWire nimmt
/// insgesamt nur 64 an. Danach bekämen auch andere Programme keinen Ton mehr.
#[derive(Default)]
pub struct Audio {
    host: Option<Host>,
}

impl Audio {
    fn host(&mut self) -> &Host {
        // Antwortet die alte nicht mehr, wurde der Audiodienst neu gestartet. Auch die
        // Ersatzschnittstelle nicht behalten, sonst käme PulseAudio nie wieder zum Zug.
        if self
            .host
            .as_ref()
            .is_some_and(|host| is_fallback(host) || host.output_devices().is_err())
        {
            self.host = None;
        }
        self.host.get_or_insert_with(audio_host)
    }

    pub fn devices(&mut self) -> Result<Vec<DeviceInfo>> {
        list_devices(self.host())
    }
}

fn list_devices(host: &Host) -> Result<Vec<DeviceInfo>> {
    let default = host.default_output_device().and_then(|d| d.id().ok());
    host.output_devices()?
        .map(|device| {
            let id = device.id()?;
            Ok(DeviceInfo {
                is_default: Some(&id) == default.as_ref(),
                id: id.to_string(),
                name: device_name(&device),
            })
        })
        .collect()
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut tone: Tone,
    target: Arc<Target>,
    events: mpsc::Sender<Event>,
) -> Result<Stream> {
    let channels = usize::from(config.channels);
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            let target = target.get();
            for frame in data.chunks_mut(channels) {
                frame.fill(T::from_sample(tone.next(target)));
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

struct Active {
    name: String,
    id: DeviceId,
    sample_rate: u32,
    _stream: Stream,
}

/// Nahe der halben Abtastrate entstünden hörbare Störtöne.
fn fits(settings: &Settings, sample_rate: u32) -> bool {
    settings.frequency <= f64::from(sample_rate) * 0.46
}

fn start(
    settings: &Settings,
    host: &Host,
    target: &Arc<Target>,
    events: &mpsc::Sender<Event>,
) -> Result<Active> {
    let device = find_device(host, &settings.device)?;
    let id = device.id()?;
    let supported = device.default_output_config()?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let sample_rate = config.sample_rate;
    if !fits(settings, sample_rate) {
        return Err(format!(
            "{} Hz ist zu hoch für dieses Gerät ({} Hz Abtastrate)",
            settings.frequency, sample_rate
        )
        .into());
    }
    let tone = Tone::new(sample_rate, FADE_SECONDS);
    let (target, tx) = (target.clone(), events.clone());
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, tone, target, tx),
        SampleFormat::F64 => build::<f64>(&device, config, tone, target, tx),
        SampleFormat::I16 => build::<i16>(&device, config, tone, target, tx),
        SampleFormat::I24 => build::<I24>(&device, config, tone, target, tx),
        SampleFormat::I32 => build::<i32>(&device, config, tone, target, tx),
        SampleFormat::U8 => build::<u8>(&device, config, tone, target, tx),
        other => Err(format!("Sampleformat {other} wird nicht unterstützt").into()),
    }?;
    Ok(Active {
        name: device_name(&device),
        id,
        sample_rate,
        _stream: stream,
    })
}

/// Bemerkt Änderungen an der Konfigurationsdatei, egal ob von Hand, per Kommandozeile oder Fenster.
struct ConfigWatch {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
}

impl ConfigWatch {
    fn new() -> Result<Self> {
        let mut watch = Self {
            path: config::path()?,
            stamp: None,
        };
        watch.stamp = watch.read_stamp();
        Ok(watch)
    }

    fn read_stamp(&self) -> Option<(SystemTime, u64)> {
        let data = std::fs::metadata(&self.path).ok()?;
        Some((data.modified().ok()?, data.len()))
    }

    /// Neue Werte nach einer Änderung. Fehlerhafte Dateien werden gemeldet und sonst ignoriert.
    fn changed(&mut self) -> Option<Settings> {
        let stamp = self.read_stamp();
        if stamp == self.stamp {
            return None;
        }
        self.stamp = stamp;
        let loaded = Settings::load(&self.path).and_then(|s| s.check().map(|()| s));
        loaded
            .inspect_err(|error| eprintln!("Neue Einstellungen nicht übernommen: {error}"))
            .ok()
    }
}

struct Engine {
    settings: Settings,
    target: Arc<Target>,
    config: ConfigWatch,
    events: mpsc::Receiver<Event>,
    running: Running,
}

impl Engine {
    fn report_active(&self, name: &str) {
        let text = format!(
            "{name}, {} Hz, {} %, {}",
            self.settings.frequency,
            self.settings.amplitude,
            self.settings.rhythm()
        );
        println!("Aktiv: {text}");
        self.running.report(&State::Active(text));
    }

    /// PulseAudio/PipeWire verschiebt Streams beim Abziehen eines Geräts stillschweigend auf ein
    /// anderes, deshalb wird das Zielgerät regelmäßig selbst geprüft.
    fn watch(&mut self, host: &Host, active: &Active) -> End {
        let mut last_check = Instant::now();
        loop {
            match self.events.recv_timeout(TICK) {
                Ok(Event::Quit) => return End::Quit,
                Ok(Event::Lost(error)) => {
                    eprintln!("Verbindung verloren: {error}");
                    return End::Lost;
                }
                Err(_) => {}
            }
            if control::stop_requested() {
                return End::Quit;
            }
            if let Some(new) = self.config.changed()
                && new != self.settings
            {
                let same_stream =
                    new.device == self.settings.device && fits(&new, active.sample_rate);
                self.settings = new;
                if !same_stream {
                    return End::Changed;
                }
                self.target.set(&self.settings);
                self.report_active(&active.name);
            }
            if last_check.elapsed() >= DEVICE_CHECK {
                last_check = Instant::now();
                let wanted = find_device(host, &self.settings.device).and_then(|d| Ok(d.id()?));
                if !wanted.is_ok_and(|id| id == active.id) {
                    println!("Ausgabegerät hat sich geändert.");
                    return End::Lost;
                }
            }
        }
    }

    /// Wartet vor dem nächsten Versuch. Liefert false, wenn das Programm enden soll.
    fn pause(&mut self) -> bool {
        let deadline = Instant::now() + RETRY;
        while let Some(rest) = deadline.checked_duration_since(Instant::now()) {
            // Folgefehler des alten Streams verwerfen, auf Strg+C aber sofort reagieren.
            if let Ok(Event::Quit) = self.events.recv_timeout(rest.min(TICK)) {
                return false;
            }
            if control::stop_requested() {
                return false;
            }
            if let Some(new) = self.config.changed() {
                self.settings = new;
                break;
            }
        }
        true
    }

    fn fade_out(&self) {
        self.target.silence();
        std::thread::sleep(Duration::from_secs_f64(FADE_SECONDS + 0.2));
    }
}

/// Spielt den Ton, bis das Programm beendet wird.
/// Ändert sich unterwegs die Konfigurationsdatei, gelten ab dann deren Werte.
pub fn run(settings: Settings) -> Result<()> {
    let running = Running::new()?;
    let (tx, events) = mpsc::channel();
    let quit = tx.clone();
    ctrlc::set_handler(move || {
        let _ = quit.send(Event::Quit);
    })?;
    let mut engine = Engine {
        target: Arc::new(Target::new(&settings)),
        settings,
        config: ConfigWatch::new()?,
        events,
        running,
    };

    let mut audio = Audio::default();
    let mut last_error = String::new();
    loop {
        let host = audio.host();
        engine.target.set(&engine.settings);
        match start(&engine.settings, host, &engine.target, &tx) {
            Ok(active) => {
                last_error.clear();
                engine.report_active(&active.name);
                match engine.watch(host, &active) {
                    End::Quit => {
                        engine.fade_out();
                        return Ok(());
                    }
                    End::Changed => {
                        engine.fade_out();
                        continue;
                    }
                    End::Lost => engine
                        .running
                        .report(&State::Waiting("Verbindung wird neu aufgebaut".into())),
                }
            }
            Err(error) => {
                let text = error.to_string();
                if text != last_error {
                    eprintln!("{text}. Neuer Versuch alle {} s.", RETRY.as_secs());
                    engine.running.report(&State::Waiting(text.clone()));
                    last_error = text;
                }
            }
        }
        if !engine.pause() {
            return Ok(());
        }
    }
}
