//! WASAPI: loopback capture of the default output, and its mute switch.

use std::mem::ManuallyDrop;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::{Duration, Instant};
use windows::core::{implement, w, Error, Interface, Ref, Result, HRESULT, HSTRING, PWSTR};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::timeBeginPeriod;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
use windows::Win32::System::Variant::VT_BLOB;

pub const RATE: u32 = 48_000;
/// Windows converts to 48 kHz float stereo for us.
const FLAGS: u32 =
    AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn take_string(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn default_id() -> Result<String> {
    unsafe { enumerator()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.GetId().map(take_string) }
}

fn volume() -> Result<IAudioEndpointVolume> {
    unsafe { enumerator()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None) }
}

/// The phone keeps playing while the PC is muted, see `everything_played`.
pub fn is_muted() -> bool {
    volume().and_then(|v| unsafe { v.GetMute() }).is_ok_and(|m| m.as_bool())
}

pub fn set_muted(on: bool) {
    let _ = volume().and_then(|v| unsafe { v.SetMute(on, std::ptr::null()) });
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Activated(SyncSender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.try_send(());
        Ok(())
    }
}

/// What all programs except this one play, before the volume and mute of the device.
/// Ordinary loopback goes silent with the PC on some drivers. Needs Windows 10 2004.
fn everything_played() -> Result<IAudioClient> {
    unsafe {
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            ..Default::default()
        };
        params.Anonymous.ProcessLoopbackParams = AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
            TargetProcessId: std::process::id(),
            ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
        };
        // Not dropped: that would free `params`, which is on the stack.
        let mut variant = ManuallyDrop::new(PROPVARIANT::default());
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_BLOB;
        inner.Anonymous.blob = BLOB { cbSize: size_of_val(&params) as u32, pBlobData: &mut params as *mut _ as *mut u8 };

        let (sender, done) = sync_channel(1);
        let handler: IActivateAudioInterfaceCompletionHandler = Activated(sender).into();
        let device = VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK;
        let operation = ActivateAudioInterfaceAsync(device, &IAudioClient::IID, Some(&*variant), &handler)?;
        done.recv_timeout(Duration::from_secs(5)).map_err(|_| Error::from(E_FAIL))?;
        let (mut result, mut client) = (HRESULT(0), None);
        operation.GetActivateResult(&mut result, &mut client)?;
        result.ok()?;
        client.ok_or_else(|| Error::from(E_FAIL))?.cast()
    }
}

/// Captures the default output until it changes. `sink` gets interleaved stereo.
fn capture(sink: &mut impl FnMut(&[f32]), healthy: &mut impl FnMut()) -> Result<()> {
    let id = default_id()?;
    unsafe {
        let client = everything_played().or_else(|_| -> Result<IAudioClient> {
            enumerator()?.GetDevice(&HSTRING::from(id.as_str()))?.Activate(CLSCTX_ALL, None)
        })?;
        let format = WAVEFORMATEX {
            wFormatTag: 3, // IEEE float
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, FLAGS, 200 * 10_000, 0, &format, None)?;
        let service: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        healthy();
        let mut silence = Vec::new();
        let mut check = Instant::now();
        loop {
            while service.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                service.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let len = frames as usize * 2;
                if len == 0 || data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    silence.resize(len, 0.0);
                    sink(&silence);
                } else {
                    sink(std::slice::from_raw_parts(data as *const f32, len));
                }
                service.ReleaseBuffer(frames)?;
            }
            if check.elapsed() > Duration::from_secs(1) {
                check = Instant::now();
                if default_id()? != id {
                    return client.Stop();
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Never returns: follows the default device and reopens it after errors.
pub fn run(mut sink: impl FnMut(&[f32]), mut state: impl FnMut(Option<String>)) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut task = 0;
        let _ = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task);
        timeBeginPeriod(1);
    }
    loop {
        if let Err(e) = capture(&mut sink, &mut || state(None)) {
            state(Some(e.message()));
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mutes this PC for eight seconds, to check that phones still get the sound.
    #[test]
    #[ignore]
    fn mute_for_a_while() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let before = is_muted();
        set_muted(true);
        let muted = is_muted();
        std::thread::sleep(Duration::from_secs(8));
        set_muted(before);
        assert!(muted && is_muted() == before);
    }
}
