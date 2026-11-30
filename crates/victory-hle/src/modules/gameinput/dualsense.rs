//! DualSense HID input through the Windows HID class driver, over USB or
//! Bluetooth.

use std::time::{Duration, Instant};

use hidapi::{BusType, HidApi, HidDevice, HidResult};

use super::{
    A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, PadState, RIGHT, RIGHT_SHOULDER,
    RIGHT_STICK, UP, VIEW, X, Y,
};

const SONY: u16 = 0x054c;
const DUALSENSE: u16 = 0x0ce6;
/// The USB input report's length; a Bluetooth report is longer.
const REPORT_LEN: usize = 64;
/// Enough for both: the Bluetooth input report 0x31 is 78 bytes.
const REPORT_MAX: usize = 128;
const RECHECK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct DualSense {
    device: Option<HidDevice>,
    state: Option<PadState>,
    retry_at: Option<Instant>,
}

impl DualSense {
    pub(super) fn poll(&mut self) -> Option<PadState> {
        if self.device.is_none() {
            let now = Instant::now();
            if self.retry_at.is_some_and(|retry| now < retry) {
                return None;
            }
            self.retry_at = Some(now + RECHECK);
            match open() {
                Ok(device) => self.device = device,
                Err(error) => tracing::debug!(%error, "could not open DualSense"),
            }
        }

        let device = self.device.as_ref()?;
        let mut report = [0; REPORT_MAX];
        // Drain queued reports without waiting. Keep the bound even when a
        // device submits reports faster than the host can consume them.
        for _ in 0..32 {
            match device.read_timeout(&mut report, 0) {
                Ok(0) => break,
                Ok(len) => {
                    if let Some(state) = report.get(..len).and_then(decode) {
                        if self.state.is_none() {
                            tracing::info!("DualSense input connected");
                        }
                        if self
                            .state
                            .is_none_or(|previous| previous.buttons != state.buttons)
                        {
                            tracing::debug!(buttons = state.buttons, "DualSense buttons");
                        }
                        self.state = Some(state);
                    }
                }
                Err(error) => {
                    tracing::debug!(%error, "DualSense input disconnected");
                    self.device = None;
                    self.state = None;
                    self.retry_at = Some(Instant::now() + RECHECK);
                    break;
                }
            }
        }
        self.state
    }
}

fn open() -> HidResult<Option<HidDevice>> {
    let api = HidApi::new()?;
    let mut chosen: Option<hidapi::DeviceInfo> = None;
    for device in api.device_list() {
        if device.vendor_id() != SONY
            || device.product_id() != DUALSENSE
            || device.usage_page() != 0x01
            || device.usage() != 0x05
        {
            continue;
        }
        match device.bus_type() {
            // Wired first: with the cable in, a paired Bluetooth link can be
            // still listed and answer with stale reports of its own.
            BusType::Usb => {
                chosen = Some(device.clone());
                break;
            }
            BusType::Bluetooth => {
                if chosen.is_none() {
                    chosen = Some(device.clone());
                }
            }
            _ => {}
        }
    }
    chosen.map(|device| device.open_device(&api)).transpose()
}

fn axis(value: u8) -> f32 {
    let offset = f32::from(value) - 128.0;
    (offset / 127.0).max(-1.0)
}

/// The USB report begins with its ID, four stick axes, two trigger axes,
/// a sequence byte, and the hat/face and shoulder/system button fields. The
/// Bluetooth report 0x31 carries a header byte, then the same axes, then its
/// own sequence number, so its buttons are one byte later.
fn decode(report: &[u8]) -> Option<PadState> {
    let (lx, ly, rx, ry, lt, rt, face, shoulders) = match *report.first()? {
        // The USB report, and the Bluetooth link's compatibility report: the
        // same fields, padded past 64 bytes.
        0x01 if report.len() >= REPORT_LEN => (
            report[1], report[2], report[3], report[4],
            report[5], report[6], report[8], report[9],
        ),
        0x31 if report.len() >= 11 => (
            report[2], report[3], report[4], report[5],
            report[6], report[7], report[9], report[10],
        ),
        _ => return None,
    };
    let hat = [
        UP,
        UP | RIGHT,
        RIGHT,
        DOWN | RIGHT,
        DOWN,
        DOWN | LEFT,
        LEFT,
        UP | LEFT,
    ];
    let buttons = hat.get(usize::from(face & 0xf)).copied().unwrap_or(0);
    let bits = u16::from(face) | u16::from(shoulders) << 8;
    let mapping = [
        (4, X),
        (5, A),
        (6, B),
        (7, Y),
        (8, LEFT_SHOULDER),
        (9, RIGHT_SHOULDER),
        (12, VIEW),
        (13, MENU),
        (14, LEFT_STICK),
        (15, RIGHT_STICK),
    ];
    Some(PadState {
        buttons: mapping.iter().fold(buttons, |all, (host, title)| {
            if bits & (1 << host) != 0 {
                all | title
            } else {
                all
            }
        }),
        left_trigger: f32::from(lt) / 255.0,
        right_trigger: f32::from(rt) / 255.0,
        // The title's sticks are the other way round from the report's pairs:
        // with the pair as the pad names them, the character moved with the
        // camera stick and the camera turned with the moving one.
        left_x: axis(rx),
        left_y: -axis(ry),
        right_x: axis(lx),
        right_y: -axis(ly),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_usb_buttons_hat_and_axes() {
        let mut report = [0; REPORT_LEN];
        report[..10].copy_from_slice(&[1, 255, 0, 128, 255, 0, 255, 0, 0x21, 0x51]);
        assert_eq!(
            decode(&report),
            Some(PadState {
                buttons: A | UP | RIGHT | LEFT_SHOULDER | VIEW | LEFT_STICK,
                left_x: 0.0,
                left_y: -1.0,
                right_x: 1.0,
                right_y: 1.0,
                right_trigger: 1.0,
                ..PadState::default()
            })
        );
        report[..10].copy_from_slice(&[1, 128, 128, 128, 128, 0, 0, 0, 8, 0]);
        assert_eq!(decode(&report), Some(PadState::default()));
        assert_eq!(decode(&report[..10]), None);
    }

    #[test]
    fn maps_bluetooth_buttons_hat_and_axes() {
        // Report 0x31: id, header byte, axes, its own sequence number, then
        // the button fields one byte later than the USB report's.
        let mut report = [0; 78];
        report[..11].copy_from_slice(&[0x31, 7, 255, 0, 128, 255, 0, 255, 0, 0x21, 0x51]);
        assert_eq!(
            decode(&report),
            Some(PadState {
                buttons: A | UP | RIGHT | LEFT_SHOULDER | VIEW | LEFT_STICK,
                left_x: 0.0,
                left_y: -1.0,
                right_x: 1.0,
                right_y: 1.0,
                right_trigger: 1.0,
                ..PadState::default()
            })
        );
        report[..11].copy_from_slice(&[0x31, 8, 128, 128, 128, 128, 0, 0, 1, 8, 0]);
        assert_eq!(decode(&report), Some(PadState::default()));
        assert_eq!(decode(&report[..9]), None);
    }

    #[test]
    fn maps_the_bluetooth_compatibility_report() {
        // Over Bluetooth the link also sends report 0x01, padded to 78 bytes:
        // the USB fields are in their USB places.
        let mut report = [0; 78];
        report[..10].copy_from_slice(&[0x01, 255, 0, 128, 255, 0, 255, 0, 0x21, 0x51]);
        assert_eq!(
            decode(&report),
            Some(PadState {
                buttons: A | UP | RIGHT | LEFT_SHOULDER | VIEW | LEFT_STICK,
                left_x: 0.0,
                left_y: -1.0,
                right_x: 1.0,
                right_y: 1.0,
                right_trigger: 1.0,
                ..PadState::default()
            })
        );
    }
}
