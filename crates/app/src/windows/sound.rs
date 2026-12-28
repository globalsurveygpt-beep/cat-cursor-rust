//! Plays a sound to its end. Every sound has its own thread, so waiting here is fine.

use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::*;

use crate::sounds::Wave;

pub fn speak(w: &Wave) {
    let align = w.channels * 2;
    let how = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: w.channels,
        nSamplesPerSec: w.rate,
        nAvgBytesPerSec: w.rate * u32::from(align),
        nBlockAlign: align,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let (mut to, size) = (HWAVEOUT::default(), size_of::<WAVEHDR>() as u32);
    // SAFETY: the samples and the header stay where they are until the device has let go of them.
    unsafe {
        if waveOutOpen(Some(&mut to), WAVE_MAPPER, &how, None, None, CALLBACK_NULL) != 0 {
            return; // no speakers
        }
        let mut h = WAVEHDR {
            lpData: windows::core::PSTR(w.samples.as_ptr().cast_mut().cast()),
            dwBufferLength: size_of_val(&w.samples[..]) as u32,
            ..Default::default()
        };
        let header = &raw mut h;
        if waveOutPrepareHeader(to, header, size) == 0 && waveOutWrite(to, header, size) == 0 {
            let long = w.samples.len() as f64 / f64::from(w.channels) / f64::from(w.rate);
            let end = Instant::now() + Duration::from_secs_f64(long + 2.0);
            std::thread::sleep(Duration::from_secs_f64(long));
            while (&raw const (*header).dwFlags).read_volatile() & WHDR_DONE == 0 && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        waveOutReset(to);
        waveOutUnprepareHeader(to, header, size);
        waveOutClose(to);
    }
}
