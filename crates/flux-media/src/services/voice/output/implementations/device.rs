//! The sound device: whether the system has one, and the stream that plays the shared queue
//! on it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{FromSample, SizedSample};

use crate::MediaError;
use crate::services::voice::output::Shared;

/// Whether the system has a sound device to play to.
pub(crate) fn available() -> Result<(), MediaError> {
    cpal::default_host()
        .default_output_device()
        .map(|_| ())
        .ok_or_else(|| MediaError::Device("no sound output".into()))
}

pub(in crate::services::voice::output) fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, MediaError> {
    let channels = usize::from(config.channels).max(1);
    let data = shared.clone();
    let errors = shared.clone();
    device
        .build_output_stream(
            config,
            move |output: &mut [T], _| {
                let mut frames = output.chunks_exact_mut(channels);
                data.fill(|sample| match frames.next() {
                    Some(frame) => {
                        frame.fill(T::from_sample(sample));
                        true
                    }
                    None => false,
                });
                for frame in frames {
                    frame.fill(T::EQUILIBRIUM);
                }
            },
            move |error| {
                // A rerouted stream keeps playing; anything else ends it.
                if error.kind() != cpal::ErrorKind::DeviceChanged {
                    errors.failed.store(true, Ordering::Release);
                }
            },
            None,
        )
        .map_err(|error| MediaError::Device(error.to_string()))
}
