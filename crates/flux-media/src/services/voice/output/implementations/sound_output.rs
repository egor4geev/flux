use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::sync::{Arc, Mutex};

use cpal::SampleFormat;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::MediaError;
use crate::services::voice::output::{Output, Queue, Shared, build};

impl Output {
    /// Opens the default output at its own rate and `volume`; it plays what is pushed once
    /// started.
    pub fn open(position: f64, volume: f32) -> Result<Self, MediaError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| MediaError::Device("no sound output".into()))?;
        let config = device
            .default_output_config()
            .map_err(|error| MediaError::Device(error.to_string()))?;
        let volume = volume.clamp(0.0, 1.0);
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue {
                level: volume,
                ..Queue::default()
            }),
            position: AtomicU64::new(position.to_bits()),
            stopped: AtomicBool::new(false),
            starved: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            volume: AtomicU32::new(volume.to_bits()),
        });
        let rate = config.sample_rate();
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config.config(), &shared),
            SampleFormat::I16 => build::<i16>(&device, config.config(), &shared),
            SampleFormat::U16 => build::<u16>(&device, config.config(), &shared),
            SampleFormat::I32 => build::<i32>(&device, config.config(), &shared),
            SampleFormat::F64 => build::<f64>(&device, config.config(), &shared),
            other => Err(MediaError::Device(format!("samples of {other}"))),
        }?;
        Ok(Output {
            stream,
            shared,
            rate,
        })
    }

    pub fn start(&self) -> Result<(), MediaError> {
        self.stream
            .play()
            .map_err(|error| MediaError::Device(error.to_string()))
    }
}
