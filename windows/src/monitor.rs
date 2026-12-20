//! The monitor protocol: VCP register routing, the picture profile table, the settings tables and the worker that
//! talks to the monitor in the background.
//!
//! This is a port of the Linux implementation (`src/monitor.rs` of the main package). Everything that is not the
//! transport is unchanged: the same codes, the same value tables, the same recovery rules, the same worker state
//! machine. The transport is behind [`Link`], implemented by [`crate::ddc::MsiDdc`] on Windows.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    io,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use crate::cache_store;

const DDC_DEST: u8 = 0x6E;
const DDC_SRC: u8 = 0x51;

pub const VCP_BRIGHTNESS: u8 = 0x10;
pub const VCP_CONTRAST: u8 = 0x12;
pub const VCP_COLOR_TEMP: u8 = 0x14;
pub const VCP_RED: u8 = 0x16;
pub const VCP_GREEN: u8 = 0x17;
pub const VCP_BLUE: u8 = 0x18;
pub const VCP_RESET_FACTORY: u8 = 0x04;
pub const VCP_RESET_BC: u8 = 0x05;
pub const VCP_RESET_COLOR: u8 = 0x08;
pub const VCP_GAMMA: u8 = 0x26;
pub const VCP_SHARPNESS: u8 = 0x87;
pub const VCP_OSD_LANG: u8 = 0xCC;
/// MCCS power mode (plain): 1 on, 3 turns the USB hub off, 5 turns the whole monitor off.
pub const VCP_DPMS: u8 = 0xD6;
/// MCCS Input Source (plain register of 0x60): 0x0F DP-1, 0x10 DP-2, 0x11 HDMI-1, 0x12 HDMI-2.
pub const VCP_INPUT_SOURCE: u8 = 0x60;
pub const VCP_MODE: u8 = 0x22;
/// Low Blue Light 0-4 (manufacturer register).
pub const VCP_LOW_BLUE: u8 = 0xD8;

pub const VCP_USER1_RED: u8 = 0x16;
pub const VCP_USER1_GREEN: u8 = 0x17;
pub const VCP_USER1_BLUE: u8 = 0x18;
pub const VCP_USER2_RED: u8 = 0x19;
pub const VCP_USER2_GREEN: u8 = 0x1A;
pub const VCP_USER2_BLUE: u8 = 0x1B;
pub const VCP_USER3_RED: u8 = 0x1C;
pub const VCP_USER3_GREEN: u8 = 0x1D;
pub const VCP_USER3_BLUE: u8 = 0x1E;

/// Refresh rate counter 0/1 (manufacturer register).
pub const VCP_FPS_COUNTER: u8 = 0x30;
/// Refresh rate counter position 0-3.
pub const VCP_FPS_POS: u8 = 0x31;
pub const VCP_CROSSHAIR_COLOR: u8 = 0x32;
pub const VCP_STOPWATCH_TIME: u8 = 0x33;
pub const VCP_CROSSHAIR_SHAPE: u8 = 0x34;
pub const VCP_STOPWATCH_POS: u8 = 0x35;
/// Game time 1 = 15, 2 = 30, 3 = 45, 4 = 60 min.
pub const VCP_GAME_TIME_VAL: u8 = 0x36;
pub const VCP_GAME_TIME_POS: u8 = 0x37;
pub const VCP_MAGNIFIER_POS: u8 = 0x38;
/// Confirmed on P275MV PLUS: 0 = rear LEDs on, 1 = off.
pub const VCP_REAR_LED: u8 = 0x39;
/// Full Game: 0 = Wide, 1 = 25" (the monitor accepts only 0/1 over DDC).
pub const VCP_SCREEN_SIZE: u8 = 0x3A;
pub const VCP_ALIGNMENT: u8 = 0x3B;
pub const VCP_CROSSHAIR: u8 = 0x3D;
pub const VCP_STOPWATCH: u8 = 0x3E;
pub const VCP_GAME_TIME: u8 = 0x3F;

pub const VCP_COLOR_ENHANCE: u8 = 0x40;
pub const VCP_CR_ENHANCE: u8 = 0x41;
pub const VCP_SHADOW_BALANCE: u8 = 0x42;
pub const VCP_GAME_RUSH: u8 = 0x43;
pub const VCP_SUPER_RES: u8 = 0x44;
pub const VCP_NIGHT_VISION: u8 = 0x45;
pub const VCP_HALO_CONTROL: u8 = 0x46;
pub const VCP_LOCAL_DIMMING: u8 = 0x47;
pub const VCP_DYDS: u8 = 0x48;
pub const VCP_DYNAMIC_OD: u8 = 0x49;
pub const VCP_HDR: u8 = 0x4A;
pub const VCP_MAGNIFIER: u8 = 0x4B;
pub const VCP_MAGNIFIER_SIZE: u8 = 0x4C;
pub const VCP_MAGNIFIER_ZOOM: u8 = 0x4D;
pub const VCP_SATURATION_RED: u8 = 0x59;
pub const VCP_SATURATION_YELLOW: u8 = 0x5A;
pub const VCP_SATURATION_GREEN: u8 = 0x5B;
pub const VCP_SATURATION_CYAN: u8 = 0x5C;
pub const VCP_SATURATION_BLUE: u8 = 0x5D;
pub const VCP_SATURATION_MAGENTA: u8 = 0x5E;

/// Output Range lives in the manufacturer register of 0x60 (after `GET 99`), while the plain register of 0x60 is the
/// MCCS Input Source. Settings are keyed by code, so Output Range uses this key; [`route`] sends it as 0x60 after 99.
pub const VCP_OUTPUT_RANGE: u8 = 0x99;
pub const VCP_QUICK_BOOT: u8 = 0x61;
/// DCR 0/1 (manufacturer register; the plain register of 0xE1 is Low Blue Light 0-4).
pub const VCP_DCR: u8 = 0xE1;
/// Adaptive-Sync 0/1 (plain register only).
pub const VCP_ADAPTIVE_SYNC: u8 = 0xE2;
pub const VCP_HAWKEYE: u8 = 0x63;
pub const VCP_HAWKEYE_SIZE: u8 = 0x64;
pub const VCP_HAWKEYE_POS: u8 = 0x65;
pub const VCP_HAWKEYE_LEVEL: u8 = 0x66;
/// OSD show time 5-60 s (manufacturer register; the plain register of 0xC0 counts usage hours).
pub const VCP_OSD_TIME: u8 = 0xC0;
pub const VCP_OSD_H_POS: u8 = 0xC1;
pub const VCP_OSD_V_POS: u8 = 0xC2;
/// OSD transparency: OSD levels 0-5 = DDC 0-100 in steps of 20.
pub const VCP_OSD_TRANS: u8 = 0xC3;
/// Power LED: 1 off, 2 level 1, 3 level 2, 4 level 3.
pub const VCP_POWER_LED: u8 = 0xC5;
pub const VCP_POWER_SAVING: u8 = 0xC6;
pub const VCP_HUE_RED: u8 = 0x9B;
pub const VCP_HUE_YELLOW: u8 = 0x9C;
pub const VCP_HUE_GREEN: u8 = 0x9D;
pub const VCP_HUE_CYAN: u8 = 0x9E;
pub const VCP_HUE_BLUE: u8 = 0x9F;
pub const VCP_HUE_MAGENTA: u8 = 0xA0;
pub const VCP_VOLUME: u8 = 0xF6;
/// Audio mute (manufacturer register): 0 = sound, 1 = muted.
pub const VCP_MUTE: u8 = 0xF7;

/// MCCS New control value: 2 = a setting was changed in the OSD; writing 1 clears it (and 0x52).
pub const VCP_NEW_CONTROL_VALUE: u8 = 0x02;
/// Aspect ratio (manufacturer register, max 6): 1 wide, 2 4:3, 3 1:1, 4 21:9, 5 auto.
pub const VCP_RATIO: u8 = 0x24;
/// PIP/PBP: 0 off, 1 PIP, 2 PBP 1:1, 3 PBP 2:1, 4 PBP 1:2.
pub const VCP_PIP_MODE: u8 = 0x50;
/// PIP sub-signal source: 0 DP, 3 USB-C, 4 HDMI-1, 5 HDMI-2.
pub const VCP_PIP_SOURCE: u8 = 0x51;
/// Audio source: 0 auto, 3 USB-C, 4 HDMI-1, 5 HDMI-2.
pub const VCP_AUDIO_SOURCE: u8 = 0x52;
/// PIP position: 0 top right, 1 top left, 2 bottom right, 3 bottom left.
pub const VCP_PIP_POSITION: u8 = 0x53;
/// PIP size: 0 small, 1 medium, 2 large.
pub const VCP_PIP_SIZE: u8 = 0x54;
/// Swap PIP inputs: 1 = swap.
pub const VCP_PIP_SWAP: u8 = 0x55;
/// Reset PIP settings: 1 = reset.
pub const VCP_PIP_RESET: u8 = 0x56;
/// Input selection: 0 auto, 1 DP-1, 3 USB-C (DP-2), 4 HDMI-1, 5 HDMI-2.
pub const VCP_INPUT_SELECT: u8 = 0x57;
/// USB hub follows: 0 USB-C, 1 USB-B.
pub const VCP_USB_HUB_SOURCE: u8 = 0x5F;
/// OSD lock: 0 off, 1 on.
pub const VCP_OSD_LOCK: u8 = 0xC4;
/// Front button lock (MCCS OSD/Button control, plain): 1 = buttons 2 and 3 locked, 2 = unlocked.
pub const VCP_BUTTON_LOCK: u8 = 0xCA;
/// Eyeshield reminder: 0 off, 1 = 30 min ... 8 = 4 h (writes over DDC confirmed only for 0 and 1).
pub const VCP_EYESHIELD_REMINDER: u8 = 0xD4;
/// USB power in sleep: 0 off, 1 on.
pub const VCP_USB_POWER_SLEEP: u8 = 0xD5;
/// MCCS Display Application (plain): 0 standard, 3 movie, 5 games.
pub const VCP_DISPLAY_APPLICATION: u8 = 0xDC;
/// Second Adaptive-Sync switch (manufacturer register, 0/1).
pub const VCP_ADAPTIVE_SYNC_ALT: u8 = 0xE4;
/// LED effects (manufacturer registers).
pub const VCP_LED_COLOR: u8 = 0xE5;
pub const VCP_LED_STRENGTH: u8 = 0xE6;
pub const VCP_LED_MODE: u8 = 0xE7;
pub const VCP_LED_FRONT_COLOR: u8 = 0xE8;
pub const VCP_LED_REAR_COLOR: u8 = 0xE9;
/// Manufacturer factory reset: `SET 99 = 0` -> `SET C7 = 0` (value 1 does nothing).
pub const VCP_VENDOR_FACTORY_RESET: u8 = 0xC7;

const VCP_REFRESH_RATE: u8 = 0xAE;
pub const VCP_VERSION: u8 = 0xDF;
const VCP_USAGE_TIME: u8 = 0xF3;
const VCP_FIRMWARE: u8 = 0xFE;
const VCP_DDCCI_INIT: u8 = 0x99;
/// Minimum start-to-start interval of requests (reads and writes); shorter gaps produce many lost replies.
pub const REQUEST_GAP: Duration = Duration::from_millis(100);
/// Pause after a failed reply (as the manufacturer's program).
const RETRY_WAIT: Duration = Duration::from_millis(324);
const UNSUPPORTED_WAIT: Duration = Duration::from_millis(200);
/// Pause between a write and its read-back.
const VERIFY_DELAY: Duration = Duration::from_millis(50);
const READ_TRIES: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct VcpReply {
    pub maximum: u16,
    pub current: u16,
}

/// Custom profiles have even codes (Standard Custom = 2 ... DyDs/LD Custom = 0x1E), Default profiles odd ones.
pub fn is_custom_profile(scene_id: u8) -> bool {
    scene_id.is_multiple_of(2)
}

/// Outcome of a read.
#[derive(Debug)]
pub enum FrameError {
    /// The monitor is busy or did not answer: a fragment was not consumed.
    Null,
    /// Bytes that are not a reply: the monitor did not answer in time or is in an outage.
    Garbage,
    /// Valid reply with status "unsupported" (sometimes transient).
    Unsupported,
    Io(io::Error),
}

impl FrameError {
    pub fn describe(&self) -> String {
        match self {
            FrameError::Null => "NULL reply".into(),
            FrameError::Garbage => "invalid reply".into(),
            FrameError::Unsupported => "unsupported".into(),
            FrameError::Io(error) => format!("I/O: {error}"),
        }
    }
}

/// Register a setting lives in (docs/p275mv_plus.md, "Dostęp do kodów").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Manufacturer register: read `GET 99` -> `GET code`, write `SET 99 = v` -> `SET code = v`.
    Vendor,
    /// Codes 00-1E: read plain (after `GET 99` they select a profile table stream), written with `99` like VMW.
    Table,
    /// Standard MCCS register: plain read and plain write.
    Plain,
}

#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub code: u8,
    pub access: Access,
    /// Read the value back after a write (actions such as resets and power modes cannot be verified).
    pub verify: bool,
}

impl Route {
    /// Value of a reply. Manufacturer registers such as 0x51/0x52/0x57 answer `ff05/69xx`: the low byte is the value.
    fn value(&self, reply: VcpReply) -> u16 {
        if self.access == Access::Vendor
            && reply.maximum >> 8 == 0xFF
            && reply.maximum != 0xFFFF
            && reply.current > 0xFF
        {
            reply.current & 0xFF
        } else {
            reply.current
        }
    }
}

impl Default for Route {
    fn default() -> Self {
        Self { code: 0, access: Access::Plain, verify: false }
    }
}

/// Codes whose working register is the plain MCCS one, although some of them also answer after `GET 99`.
const PLAIN_CODES: &[u8] = &[
    0x02, // New control value
    0x39, // LED: only a plain SET changes it
    VCP_INPUT_SOURCE,
    0x62, // Volume (MCCS mirror of 0xF6)
    0x68, // OSD language (0 = English)
    0x69, // input signal active lines
    0x6C, 0x6E, 0x70, // video black level R/G/B
    0x8D, // Audio mute (MCCS mirror of 0xF7, inverted)
    0xAC, 0xAE, // signal frequencies
    0xB0, // save/restore settings
    0xC8, // controller type
    VCP_BUTTON_LOCK,
    VCP_OSD_LANG,
    VCP_DPMS,
    VCP_DISPLAY_APPLICATION,
    VCP_VERSION,
    VCP_ADAPTIVE_SYNC,
    VCP_USAGE_TIME,
    VCP_FIRMWARE,
];

/// MCCS restore commands: written plain with value 1 (0x04 factory, 0x05 brightness/contrast, 0x06 geometry,
/// 0x08 colors, 0x0A TV).
const RESET_CODES: [u8; 5] = [0x04, 0x05, 0x06, 0x08, 0x0A];

pub fn route(key: u8) -> Route {
    if key == VCP_OUTPUT_RANGE {
        return Route { code: VCP_INPUT_SOURCE, access: Access::Vendor, verify: true };
    }
    let access = if RESET_CODES.contains(&key) || PLAIN_CODES.contains(&key) {
        Access::Plain
    } else if key <= 0x1E {
        Access::Table
    } else {
        Access::Vendor
    };
    let verify = !RESET_CODES.contains(&key)
        && ![
            VCP_MODE,
            VCP_NEW_CONTROL_VALUE,
            0xB0,
            VCP_VENDOR_FACTORY_RESET,
            VCP_DPMS,
            VCP_PIP_SWAP,
            VCP_PIP_RESET,
            VCP_ADAPTIVE_SYNC,
            VCP_ADAPTIVE_SYNC_ALT,
            VCP_PIP_MODE,
            VCP_SCREEN_SIZE,
            VCP_INPUT_SELECT,
        ]
        .contains(&key);
    Route { code: key, access, verify }
}

/// Result of reading a written setting back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readback {
    Confirmed,
    /// The monitor reports another value (write lost, rejected or adjusted).
    Differs(u16),
    Unreadable,
}

/// Whether a write can be checked by reading the setting back (actions such as resets cannot).
pub fn is_verifiable(key: u8) -> bool {
    route(key).verify
}

/// Writes that are never sent: `0x22 = 0` and `0xF0` (values 1 and 2 turn the monitor off).
pub fn check_write(key: u8, value: u16) -> io::Result<()> {
    if (key == VCP_MODE && value == 0) || key == 0xF0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("VCP 0x{key:02X} = {value} is blocked"),
        ));
    }
    Ok(())
}

// ───────────────────────────── transport ─────────────────────────────

/// The DDC/CI primitives the protocol needs; implemented by the `dxva2` transport.
pub trait Link {
    /// Waits until the minimum start-to-start interval between two requests has passed.
    fn pace(&mut self);
    /// One `GET` frame. `vendor` marks a read of the manufacturer register (`GET 99` preceded it).
    fn read_frame(&mut self, code: u8, vendor: bool) -> Result<VcpReply, FrameError>;
    /// One `SET` frame; there is no reply.
    fn write_frame(&mut self, code: u8, value: u16) -> Result<(), FrameError>;
    /// Two valid replies in a row; clears [`Link::needs_settle`].
    fn settle(&mut self) -> bool;
    fn needs_settle(&self) -> bool;
    fn set_needs_settle(&mut self, value: bool);
    /// Current Windows display device name (`\\.\DISPLAY1`, etc.), if known by the transport.
    fn connector(&self) -> Option<&str> {
        None
    }
}

/// The protocol on top of a [`Link`]: register routing, validation, retries and the profile table stream.
pub struct MsiDdc<L: Link> {
    pub link: L,
}

impl<L: Link> MsiDdc<L> {
    pub fn new(link: L) -> Self {
        Self { link }
    }

    /// Sends a write the way the manufacturer's program does, without checking the result.
    ///
    /// Manufacturer and table registers: `SET 99 = value`, then `SET code = value`; plain MCCS registers:
    /// `SET code = value`. An I/O error (usually a short outage of the monitor) is retried once.
    pub fn send_vcp(&mut self, key: u8, value: u16) -> io::Result<()> {
        check_write(key, value)?;
        let route = route(key);
        let mut last_err = None;
        for attempt in 0..3 {
            if attempt > 0 {
                self.link.set_needs_settle(true);
                thread::sleep(RETRY_WAIT);
            }
            match self.send_write(route, value) {
                Ok(()) => return Ok(()),
                Err(error) => {
                    log!(
                        "[DDC] VCP 0x{:02X} write failed (attempt {}): {error}",
                        route.code,
                        attempt + 1
                    );
                    last_err = Some(error);
                }
            }
        }
        Err(last_err.unwrap())
    }

    /// Reads a written setting back (some time after the write, see `VERIFY_DELAY`).
    pub fn verify_vcp(&mut self, key: u8, value: u16) -> Readback {
        let route = route(key);
        match self.read_register(route, 3) {
            Ok(reply) => {
                let current = route.value(reply);
                if current == value { Readback::Confirmed } else { Readback::Differs(current) }
            }
            Err(error) => {
                log!("[DDC] VCP 0x{:02X} verify read failed: {}", route.code, error.describe());
                Readback::Unreadable
            }
        }
    }

    /// Writes a setting and waits for the read-back; a write whose read-back differs is sent once more.
    pub fn set_vcp(&mut self, key: u8, value: u16) -> io::Result<Option<u16>> {
        let mut actual = None;
        for attempt in 0..2 {
            self.send_vcp(key, value)?;
            if !is_verifiable(key) {
                return Ok(None);
            }
            thread::sleep(VERIFY_DELAY);
            match self.verify_vcp(key, value) {
                Readback::Confirmed | Readback::Unreadable => return Ok(None),
                Readback::Differs(current) => actual = Some(current),
            }
            if attempt == 0 {
                log!("[DDC] VCP 0x{key:02X} = {value} not confirmed (read {actual:?}), resending");
            }
        }
        Ok(actual)
    }

    fn send_write(&mut self, route: Route, value: u16) -> io::Result<()> {
        if self.link.needs_settle() {
            self.link.settle();
        }
        if route.access != Access::Plain {
            self.link.write_frame(VCP_DDCCI_INIT, value).map_err(frame_error)?;
        }
        self.link.write_frame(route.code, value).map_err(frame_error)
    }

    /// Reads a setting from the register it lives in (see [`route`]), with validation and retries.
    pub fn get_vcp_reply(&mut self, key: u8) -> io::Result<VcpReply> {
        let route = route(key);
        self.read_register(route, READ_TRIES)
            .map_err(|error| io::Error::other(format!("VCP 0x{:02X}: {}", route.code, error.describe())))
    }

    pub fn get_vcp(&mut self, key: u8) -> io::Result<u16> {
        let route = route(key);
        self.get_vcp_reply(key).map(|reply| route.value(reply))
    }

    /// Plain register of 0x52 (MCCS Active control): code of the setting changed last.
    pub fn get_active_control(&mut self) -> io::Result<u8> {
        let route = Route { code: 0x52, access: Access::Plain, verify: false };
        self.read_register(route, READ_TRIES)
            .map(|reply| reply.current as u8)
            .map_err(|error| io::Error::other(format!("VCP 0x52: {}", error.describe())))
    }

    fn read_register(&mut self, route: Route, tries: usize) -> Result<VcpReply, FrameError> {
        let mut last = FrameError::Garbage;
        for _ in 0..tries {
            if self.link.needs_settle() {
                self.link.settle();
            }
            match self.read_register_once(route) {
                Ok(reply) => return Ok(reply),
                // "Unsupported" is sometimes transient; it does not disturb the bus.
                Err(FrameError::Unsupported) => {
                    last = FrameError::Unsupported;
                    thread::sleep(UNSUPPORTED_WAIT);
                }
                Err(error) => {
                    last = error;
                    self.link.set_needs_settle(true);
                    thread::sleep(RETRY_WAIT);
                }
            }
        }
        Err(last)
    }

    fn read_register_once(&mut self, route: Route) -> Result<VcpReply, FrameError> {
        if route.access != Access::Vendor {
            return self.link.read_frame(route.code, false);
        }
        let init = self.link.read_frame(VCP_DDCCI_INIT, false)?;
        if init.maximum != 0xFAFA || init.current != 0xFAFA {
            return Err(FrameError::Garbage);
        }
        let reply = self.link.read_frame(route.code, true)?;
        if route.code == VCP_MODE {
            // GET 99 -> GET 22 -> GET 00..1E would read a profile table: close the sequence.
            let _ = self.link.read_frame(VCP_VERSION, false);
            // Reject the plain fallback reply (0xFFFF / 0x0001) that the monitor returns mid-switch or when [99] lapses.
            if reply.maximum != 0x0026 || !(1..=30).contains(&reply.current) {
                return Err(FrameError::Garbage);
            }
        }
        Ok(reply)
    }
}

fn frame_error(error: FrameError) -> io::Error {
    io::Error::other(error.describe())
}

// ───────────────────────────── values ─────────────────────────────

pub const COLOR_TEMP_VALUES: [u16; 6] = [0x05, 0x06, 0x08, 0x0b, 0x0c, 0x0d];
pub const OUTPUT_RANGE_VALUES: [u16; 3] = [0, 1, 2];
pub const HDR_VALUES: [u16; 4] = [0, 1, 2, 3];
/// Gamma 1.8, 2.0, 2.2, 2.4, 2.6, S-Curve.
pub const GAMMA_VALUES: [u16; 6] = [2, 4, 6, 8, 10, 12];
pub const NIGHT_VISION_VALUES: [u16; 5] = [0, 1, 2, 3, 4];
pub const DYNAMIC_OD_VALUES: [u16; 5] = [0, 1, 2, 3, 4];
/// Local Dimming Off, Low, Smooth, Medium, High (the monitor accepts only 2-6).
pub const LOCAL_DIMMING_VALUES: [u16; 5] = [2, 3, 4, 5, 6];
pub const DYDS_VALUES: [u16; 7] = [2, 3, 4, 5, 6, 7, 8];
pub const POWER_SAVING_VALUES: [u16; 3] = [0, 1, 2];
pub const SATURATION_CODES: [u8; 6] = [
    VCP_SATURATION_RED,
    VCP_SATURATION_GREEN,
    VCP_SATURATION_BLUE,
    VCP_SATURATION_CYAN,
    VCP_SATURATION_MAGENTA,
    VCP_SATURATION_YELLOW,
];

/// Saturation (red, green, blue, cyan, magenta, yellow, as [`SATURATION_CODES`]) that Color Enhance sets itself.
pub fn color_enhance_saturation(level: u16) -> Option<[u16; 6]> {
    Some(match level {
        1 => [53, 53, 53, 52, 52, 52],
        2 => [57, 57, 56, 53, 53, 53],
        3 => [58, 58, 58, 55, 55, 54],
        4 => [59, 59, 60, 56, 56, 55],
        5 => [61, 61, 62, 57, 57, 57],
        6 => [63, 63, 64, 59, 58, 58],
        7 => [65, 66, 67, 61, 60, 61],
        8 => [68, 69, 70, 63, 62, 63],
        9 => [71, 73, 74, 65, 64, 65],
        10 => [74, 76, 77, 67, 66, 67],
        _ => return None,
    })
}

pub const PICTURE_MODE_NAMES: [&str; 15] = [
    "Standard",
    "DyDs/ULL FPS",
    "DyDs/LD",
    "RTS Mode",
    "FPS Mode",
    "MOBA Mode",
    "Movie Mode",
    "Reading Mode",
    "Night Mode",
    "Eye Care Mode",
    "Mac View Mode",
    "E-Book Mode",
    "sRGB Mode",
    "AdobeRGB Mode",
    "DCI-P3 Mode",
];
/// Values of 0x22 per profile (order of [`PICTURE_MODE_NAMES`]). Never write 0.
pub const PICTURE_MODE_DEFAULT_VALUES: [u16; 15] = [
    0x01, 0x1B, 0x1D, 0x03, 0x05, 0x07, 0x09, 0x0B, 0x0D, 0x0F, 0x11, 0x13, 0x15, 0x17, 0x19,
];
pub const PICTURE_MODE_CUSTOM_VALUES: [Option<u16>; 15] = [
    Some(0x02),
    Some(0x1C),
    Some(0x1E),
    Some(0x04),
    Some(0x06),
    Some(0x08),
    Some(0x0A),
    Some(0x0C),
    Some(0x0E),
    Some(0x10),
    Some(0x12),
    Some(0x14),
    Some(0x16),
    Some(0x18),
    Some(0x1A),
];

/// Value lists of features (docs/p275mv_plus.md). Order = order of the OSD options.
#[allow(dead_code)]
pub mod values {
    /// LED color (0xE5): red, green, blue, yellow, purple, cyan, colorful (7: Breathe and Plain Water only).
    pub const LED_COLOR: [u16; 7] = [1, 2, 3, 4, 5, 6, 7];
    /// LED front/rear colors (0xE8, 0xE9): red, green, blue, yellow, purple, cyan.
    pub const LED_SIDE_COLOR: [u16; 6] = [1, 2, 3, 4, 5, 6];
    pub const LED_COLOR_COLORFUL: u16 = 7;
    /// LED modes that offer the "colorful" color: Breathe, Plain Water.
    pub const LED_MODES_WITH_COLORFUL: [u16; 2] = [2, 4];
    /// LED strength (0xE6): highest, standard, soft.
    pub const LED_STRENGTH: [u16; 3] = [1, 2, 3];
    /// LED mode (0xE7): normal, breathe, flicker, plain water, star, colorful pearls, colorful water.
    pub const LED_MODE: [u16; 7] = [1, 2, 3, 4, 5, 6, 7];
    /// LED mode in which front and rear colors are set separately (0xE8/0xE9).
    pub const LED_MODE_COLORFUL_WATER: u16 = 7;
    /// Rear LED (0x39): 0 = on, 1 = off.
    pub const REAR_LED_ON: u16 = 0;
    pub const REAR_LED_OFF: u16 = 1;
    /// Power LED (0xC5): off, level 1, level 2, level 3.
    pub const POWER_LED: [u16; 4] = [1, 2, 3, 4];

    /// PIP/PBP mode (0x50): off, PIP, PBP 1:1, PBP 2:1, PBP 1:2.
    pub const PIP_MODE: [u16; 5] = [0, 1, 2, 3, 4];
    pub const PIP_OFF: u16 = 0;
    /// PIP sub-signal source (0x51): DP, USB-C, HDMI-1, HDMI-2.
    pub const PIP_SOURCE: [u16; 4] = [0, 3, 4, 5];
    /// PIP position (0x53): top right, top left, bottom right, bottom left.
    pub const PIP_POSITION: [u16; 4] = [0, 1, 2, 3];
    /// PIP size (0x54): small, medium, large.
    pub const PIP_SIZE: [u16; 3] = [0, 1, 2];
    /// Audio source (0x52): auto, USB-C, HDMI-1, HDMI-2.
    pub const AUDIO_SOURCE: [u16; 4] = [0, 3, 4, 5];
    /// Input selection (0x57): auto, DP-1, USB-C (DP-2), HDMI-1, HDMI-2.
    pub const INPUT_SELECT: [u16; 5] = [0, 1, 3, 4, 5];
    /// USB hub follows (0x5F): USB-C, USB-B.
    pub const USB_HUB_SOURCE: [u16; 2] = [0, 1];

    /// Button lock (0xCA): buttons 2 and 3 locked / unlocked.
    pub const BUTTONS_LOCKED: u16 = 1;
    pub const BUTTONS_UNLOCKED: u16 = 2;
    /// Eyeshield reminder (0xD4): off, 30 min, 1 h, 1.5 h, 2 h, 2.5 h, 3 h, 3.5 h, 4 h.
    pub const EYESHIELD_REMINDER: [u16; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];

    /// Aspect ratio (0x24): wide, 4:3, 1:1, 21:9, auto.
    pub const RATIO: [u16; 5] = [1, 2, 3, 4, 5];
    pub const RATIO_AUTO: u16 = 5;
    /// Power mode (0xD6): 1 = on, 5 = monitor off.
    pub const POWER_ON: u16 = 1;
    pub const POWER_OFF: u16 = 5;
}

/// Settings the monitor turns off while PIP/PBP is active (OSD greys them out).
pub const PIP_DISABLED_CODES: &[u8] = &[
    VCP_DCR,
    VCP_HDR,
    VCP_ADAPTIVE_SYNC,
    VCP_ADAPTIVE_SYNC_ALT,
    VCP_DYDS,
    VCP_DYNAMIC_OD,
    VCP_GAME_RUSH,
    VCP_HALO_CONTROL,
    VCP_SCREEN_SIZE,
    VCP_FPS_COUNTER,
    VCP_CROSSHAIR,
    VCP_STOPWATCH,
    VCP_GAME_TIME,
    VCP_MAGNIFIER,
    VCP_ALIGNMENT,
    VCP_HAWKEYE,
];

/// Whether a setting can be changed with the given monitor state.
#[allow(dead_code)]
pub fn is_setting_available(settings: &HashMap<u8, u16>, code: u8) -> bool {
    let pip_on = settings.get(&VCP_PIP_MODE).is_some_and(|&mode| mode != values::PIP_OFF);
    if pip_on && PIP_DISABLED_CODES.contains(&code) {
        return false;
    }
    match code {
        VCP_PIP_SOURCE | VCP_PIP_POSITION | VCP_PIP_SIZE | VCP_PIP_SWAP => pip_on,
        VCP_LED_FRONT_COLOR | VCP_LED_REAR_COLOR => settings.get(&VCP_LED_MODE) == Some(&values::LED_MODE_COLORFUL_WATER),
        // "Colorful pearls" locks the other LED settings.
        VCP_LED_COLOR | VCP_LED_STRENGTH => !matches!(settings.get(&VCP_LED_MODE), Some(6)),
        _ => true,
    }
}

/// Whether the "colorful" LED color (7) can be chosen in the given LED mode (Breathe, Plain Water).
#[allow(dead_code)]
pub fn led_mode_has_colorful(mode: Option<u16>) -> bool {
    mode.is_some_and(|mode| values::LED_MODES_WITH_COLORFUL.contains(&mode))
}

pub fn picture_mode_vcp_value(index: usize, custom: bool) -> Option<u16> {
    if custom {
        PICTURE_MODE_CUSTOM_VALUES.get(index).copied().flatten()
    } else {
        PICTURE_MODE_DEFAULT_VALUES.get(index).copied()
    }
}

pub fn picture_mode_from_vcp(value: u16) -> Option<(usize, bool)> {
    if let Some(index) = PICTURE_MODE_DEFAULT_VALUES.iter().position(|&mapped| mapped == value) {
        return Some((index, false));
    }
    PICTURE_MODE_CUSTOM_VALUES
        .iter()
        .position(|&mapped| mapped == Some(value))
        .map(|index| (index, true))
}

pub fn builtin_color_temp_rgb(value: u16) -> Option<(u16, u16, u16)> {
    match value {
        0x05 => Some((48, 50, 47)),
        0x06 => Some((48, 50, 48)),
        0x08 => Some((8, 47, 50)),
        _ => None,
    }
}

pub fn is_user_color_temp(value: u16) -> bool {
    (0x0B..=0x0D).contains(&value)
}

pub fn color_temp_rgb_codes(value: u16) -> Option<(u8, u8, u8)> {
    match value {
        0x0B => Some((VCP_USER1_RED, VCP_USER1_GREEN, VCP_USER1_BLUE)),
        0x0C => Some((VCP_USER2_RED, VCP_USER2_GREEN, VCP_USER2_BLUE)),
        0x0D => Some((VCP_USER3_RED, VCP_USER3_GREEN, VCP_USER3_BLUE)),
        _ => None,
    }
}

pub fn cache_rgb_key_for_vcp_code(code: u8) -> Option<u8> {
    match code {
        VCP_USER1_RED | VCP_USER2_RED | VCP_USER3_RED => Some(VCP_RED),
        VCP_USER1_GREEN | VCP_USER2_GREEN | VCP_USER3_GREEN => Some(VCP_GREEN),
        VCP_USER1_BLUE | VCP_USER2_BLUE | VCP_USER3_BLUE => Some(VCP_BLUE),
        _ => None,
    }
}

pub fn is_color_temp_rgb_code(code: u8) -> bool {
    cache_rgb_key_for_vcp_code(code).is_some()
}

pub fn factory_reset_defaults() -> HashMap<u8, u16> {
    HashMap::from([
        (VCP_MODE, PICTURE_MODE_DEFAULT_VALUES[0]),
        // Values measured after a factory reset (brightness 90, contrast 50).
        (VCP_BRIGHTNESS, 90),
        (VCP_CONTRAST, 50),
        (VCP_SHARPNESS, 0),
        (VCP_COLOR_TEMP, 0x05),
        (VCP_RED, 48),
        (VCP_GREEN, 50),
        (VCP_BLUE, 47),
        (VCP_LOW_BLUE, 0),
        (VCP_GAMMA, GAMMA_VALUES[2]),
        (VCP_SHADOW_BALANCE, 50),
        (VCP_CR_ENHANCE, 0),
        (VCP_COLOR_ENHANCE, 0),
        (VCP_SUPER_RES, 0),
        (VCP_HUE_RED, 50),
        (VCP_HUE_GREEN, 50),
        (VCP_HUE_BLUE, 50),
        (VCP_HUE_CYAN, 50),
        (VCP_HUE_MAGENTA, 50),
        (VCP_HUE_YELLOW, 50),
        (VCP_SATURATION_RED, 50),
        (VCP_SATURATION_GREEN, 50),
        (VCP_SATURATION_BLUE, 50),
        (VCP_SATURATION_CYAN, 50),
        (VCP_SATURATION_MAGENTA, 50),
        (VCP_SATURATION_YELLOW, 50),
        (VCP_HALO_CONTROL, 0),
        (VCP_HDR, 0),
        (VCP_DCR, 0),
        (VCP_NIGHT_VISION, 0),
        (VCP_DYNAMIC_OD, 0),
        (VCP_ADAPTIVE_SYNC, 0),
        (VCP_GAME_RUSH, 1),
        (VCP_LOCAL_DIMMING, LOCAL_DIMMING_VALUES[4]),
        (VCP_DYDS, DYDS_VALUES[0]),
        (VCP_FPS_COUNTER, 0),
        (VCP_CROSSHAIR, 1),
        (VCP_STOPWATCH, 0),
        (VCP_GAME_TIME, 0),
        (VCP_MAGNIFIER, 0),
        (VCP_HAWKEYE, 0),
        (VCP_CROSSHAIR_COLOR, 8),
        (VCP_VOLUME, 50),
        (VCP_MUTE, 0),
        (VCP_OUTPUT_RANGE, OUTPUT_RANGE_VALUES[0]),
        (VCP_QUICK_BOOT, 0),
        (VCP_OSD_LANG, 0x02),
        (VCP_OSD_TIME, 10),
        (VCP_OSD_H_POS, 50),
        (VCP_OSD_V_POS, 50),
        (VCP_OSD_TRANS, 0),
        (VCP_POWER_SAVING, POWER_SAVING_VALUES[0]),
        (VCP_POWER_LED, 3),
        (VCP_REAR_LED, 0),
    ])
}

// ───────────────────────────── EDID ─────────────────────────────

const EDID_HEADER: [u8; 8] = [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];

pub fn parse_edid_name(data: &[u8]) -> Option<String> {
    if data.len() < 128 || data[0..8] != EDID_HEADER {
        return None;
    }
    let mfg = format!(
        "{}{}{}",
        (((data[8] >> 2) & 0x1F) + 64) as char,
        ((((data[8] & 0x03) << 3) | ((data[9] >> 5) & 0x07)) + 64) as char,
        ((data[9] & 0x1F) + 64) as char
    );
    for block in 0..4 {
        let offset = 54 + block * 18;
        if data[offset..offset + 4] == [0, 0, 0, 0xFC] {
            let name: String = data[offset + 5..offset + 18]
                .iter()
                .filter(|&&code| (32..=126).contains(&code))
                .map(|&code| code as char)
                .collect();
            return Some(normalize_monitor_name(&format!("{} {}", mfg, name.trim())));
        }
    }
    Some(normalize_monitor_name(&mfg))
}

pub fn parse_edid_serial(data: &[u8]) -> Option<String> {
    if data.len() < 128 || data[0..8] != EDID_HEADER {
        return None;
    }
    for block in 0..4 {
        let offset = 54 + block * 18;
        if data[offset..offset + 4] == [0, 0, 0, 0xFF] {
            let serial: String = data[offset + 5..offset + 18]
                .iter()
                .filter(|&&code| (32..=126).contains(&code))
                .map(|&code| code as char)
                .collect();
            let serial = serial.trim().to_string();
            if !serial.is_empty() {
                return Some(serial);
            }
        }
    }
    None
}

fn normalize_monitor_name(name: &str) -> String {
    let trimmed = name.trim();
    trimmed
        .strip_prefix("LHC ")
        .or_else(|| trimmed.strip_prefix("LHC"))
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

// ───────────────────────────── messages ─────────────────────────────

#[derive(Clone)]
pub struct MonitorInfo {
    pub name: String,
    pub connector: String,
    pub resolution: String,
    pub hz: u16,
    pub firm: String,
    pub usage_mins: u16,
    pub settings: HashMap<u8, u16>,
}

pub enum WorkerCmd {
    Set(u8, u16),
    /// Applies a saved monitor profile snapshot, skipping settings that already match the monitor cache.
    ApplyProfile(HashMap<u8, u16>),
    ReadUsageTime,
    /// Read the monitor info, the active profile and every setting again (refresh button).
    RefreshAll,
    /// The settings window was opened: one `0x02` read tells whether something changed in the OSD meanwhile.
    CheckOsdChanges,
    /// Firmware 2025-09-20 keeps Adaptive-Sync on in DyDs profiles; older firmware needs it off first.
    DydsWithAdaptiveSync(bool),
    Stop,
}

pub enum UiCmd {
    MonitorFound(MonitorInfo),
    /// Values read from the monitor.
    Settings(HashMap<u8, u16>),
    /// The monitor did not accept a written value and keeps this one instead (always shown).
    Corrected(HashMap<u8, u16>),
    UsageTimeUpdated(u16),
    /// The settings of the (new) picture profile have been read: its controls can be used again.
    ProfileLoaded,
    /// Monitor info read again (refresh button); `None` = not answered this time.
    InfoRefreshed { hz: Option<u16>, usage_mins: Option<u16> },
    Progress(String),
    Error(String),
    ConnectorChanged(String),
}

fn worker_cmd_code(cmd: &WorkerCmd) -> Option<u8> {
    match cmd {
        WorkerCmd::Set(code, _) => Some(*code),
        WorkerCmd::ApplyProfile(_)
        | WorkerCmd::ReadUsageTime
        | WorkerCmd::RefreshAll
        | WorkerCmd::CheckOsdChanges
        | WorkerCmd::DydsWithAdaptiveSync(_)
        | WorkerCmd::Stop => None,
    }
}

fn collapse_worker_cmds(mut batch: Vec<WorkerCmd>) -> Vec<WorkerCmd> {
    let mut seen = HashSet::new();
    let mut collapsed = Vec::with_capacity(batch.len());

    while let Some(cmd) = batch.pop() {
        let Some(code) = worker_cmd_code(&cmd) else {
            collapsed.push(cmd);
            continue;
        };
        if seen.insert(code) {
            collapsed.push(cmd);
        }
    }

    collapsed.reverse();
    collapsed
}

// ───────────────────────────── worker ─────────────────────────────

/// Settings that are read from the monitor after connecting.
fn startup_read_keys(table_read: bool) -> Vec<u8> {
    if table_read {
        return GLOBAL_SETTING_KEYS.to_vec();
    }
    let mut keys = vec![VCP_MODE];
    keys.extend_from_slice(PROFILE_SETTING_KEYS);
    keys.extend_from_slice(GLOBAL_SETTING_KEYS);
    keys
}

/// Settings of the active picture profile that can be read one by one.
const PROFILE_SETTING_KEYS: &[u8] = &[
    VCP_BRIGHTNESS,
    VCP_CONTRAST,
    VCP_SHARPNESS,
    VCP_COLOR_TEMP,
    VCP_COLOR_ENHANCE,
    VCP_CR_ENHANCE,
    VCP_SHADOW_BALANCE,
    VCP_HUE_RED,
    VCP_HUE_GREEN,
    VCP_HUE_BLUE,
    VCP_HUE_YELLOW,
    VCP_HUE_CYAN,
    VCP_HUE_MAGENTA,
    VCP_SATURATION_RED,
    VCP_SATURATION_GREEN,
    VCP_SATURATION_BLUE,
    VCP_SATURATION_YELLOW,
    VCP_SATURATION_CYAN,
    VCP_SATURATION_MAGENTA,
    VCP_LOW_BLUE,
    VCP_HDR,
    VCP_GAMMA,
    VCP_SUPER_RES,
    VCP_NIGHT_VISION,
    VCP_DYNAMIC_OD,
];

/// Settings outside the profile table, read from the monitor after connecting.
const GLOBAL_SETTING_KEYS: &[u8] = &[
    // Picture (global) & PIP mode first so lock rules (Adaptive-Sync, PIP/PBP, DCR, Local Dimming) are up to date right away.
    VCP_ADAPTIVE_SYNC,
    VCP_PIP_MODE,
    VCP_DCR,
    VCP_LOCAL_DIMMING,
    VCP_DYDS,
    VCP_RATIO,
    VCP_EYESHIELD_REMINDER,
    // Game Aid
    VCP_SCREEN_SIZE,
    VCP_FPS_COUNTER,
    VCP_FPS_POS,
    VCP_CROSSHAIR,
    VCP_CROSSHAIR_SHAPE,
    VCP_CROSSHAIR_COLOR,
    VCP_STOPWATCH,
    VCP_STOPWATCH_TIME,
    VCP_STOPWATCH_POS,
    VCP_GAME_TIME,
    VCP_GAME_TIME_VAL,
    VCP_GAME_TIME_POS,
    VCP_MAGNIFIER,
    VCP_MAGNIFIER_SIZE,
    VCP_MAGNIFIER_ZOOM,
    VCP_MAGNIFIER_POS,
    VCP_HAWKEYE,
    VCP_HAWKEYE_SIZE,
    VCP_HAWKEYE_POS,
    VCP_HAWKEYE_LEVEL,
    // Inputs, PIP/PBP, USB
    VCP_INPUT_SOURCE,
    VCP_INPUT_SELECT,
    VCP_OUTPUT_RANGE,
    VCP_PIP_SOURCE,
    VCP_PIP_POSITION,
    VCP_PIP_SIZE,
    VCP_AUDIO_SOURCE,
    VCP_USB_HUB_SOURCE,
    VCP_USB_POWER_SLEEP,
    // Audio
    VCP_VOLUME,
    VCP_MUTE,
    // LED
    VCP_REAR_LED,
    VCP_POWER_LED,
    VCP_LED_MODE,
    VCP_LED_COLOR,
    VCP_LED_STRENGTH,
    VCP_LED_FRONT_COLOR,
    VCP_LED_REAR_COLOR,
    // OSD and system
    VCP_OSD_LANG,
    VCP_OSD_TIME,
    VCP_OSD_H_POS,
    VCP_OSD_V_POS,
    VCP_OSD_TRANS,
    VCP_OSD_LOCK,
    VCP_BUTTON_LOCK,
    VCP_QUICK_BOOT,
    VCP_POWER_SAVING,
];

/// Global registers excluded from user profiles (inputs, locks, routing, and OSD/power preferences).
const NON_PROFILE_GLOBAL_KEYS: &[u8] = &[
    VCP_INPUT_SOURCE,
    VCP_INPUT_SELECT,
    VCP_PIP_SOURCE,
    VCP_AUDIO_SOURCE,
    VCP_USB_HUB_SOURCE,
    VCP_USB_POWER_SLEEP,
    VCP_POWER_LED,
    VCP_OSD_LANG,
    VCP_OSD_TIME,
    VCP_OSD_H_POS,
    VCP_OSD_V_POS,
    VCP_OSD_TRANS,
    VCP_OSD_LOCK,
    VCP_BUTTON_LOCK,
    VCP_QUICK_BOOT,
    VCP_POWER_SAVING,
];

/// Returns `true` when `code` belongs in saved and applied monitor profiles.
pub fn is_profile_setting(code: u8) -> bool {
    code == VCP_MODE
        || PROFILE_SETTING_KEYS.contains(&code)
        || matches!(code, VCP_RED | VCP_GREEN | VCP_BLUE)
        || (GLOBAL_SETTING_KEYS.contains(&code) && !NON_PROFILE_GLOBAL_KEYS.contains(&code))
}

/// Drops non-profile registers so saved and loaded snapshots never switch inputs or lock the OSD.
pub fn filter_profile_values(values: HashMap<u8, u16>) -> HashMap<u8, u16> {
    values
        .into_iter()
        .filter(|&(code, _)| is_profile_setting(code))
        .collect()
}

/// Applies profile filtering for automatic events. When Auto HDR owns the transition, the monitor HDR register
/// must not be written by the picture profile after Windows HDR has been enabled.
pub fn filter_auto_profile_values(values: HashMap<u8, u16>, auto_hdr: bool) -> HashMap<u8, u16> {
    let mut values = filter_profile_values(values);
    if auto_hdr {
        values.remove(&VCP_HDR);
    }
    values
}

/// Settings read per worker step, so user commands are not delayed by a long read.
const READ_CHUNK: usize = 4;
/// Pause after a reset before its results are read back.
const RESET_SETTLE: Duration = Duration::from_millis(1500);
/// Pause after a picture-mode switch (`0x22`) before reading its profile table back (measured ~810 ms on hardware).
const MODE_SETTLE: Duration = Duration::from_millis(950);
/// Read-backs of one write: the first mismatch resends the value, the last one reports what the monitor keeps.
const VERIFY_ATTEMPTS: u8 = 3;
/// Pause before the last read-back of a write.
const FINAL_VERIFY_DELAY: Duration = Duration::from_millis(1200);
/// Settings written by the app are not re-read after an OSD-change flag for this long.
const OWN_WRITE_QUIET: Duration = Duration::from_secs(5);
/// Settings whose register does not reliably show a written value (the OSD does change): a mismatch is only logged.
const UNRELIABLE_READBACK: &[u8] = &[VCP_HALO_CONTROL];
/// Pause before settings that depend on a write are read back.
const DEPENDENT_READ_DELAY: Duration = Duration::from_millis(800);

/// Background work of the worker. User commands always go first; the UI is never blocked.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Task {
    /// Read a written setting back; `attempt` counts read-backs of this write.
    Verify { code: u8, value: u16, attempt: u8 },
    /// Read the active profile number and its table.
    RefreshProfile,
    /// Read settings from the monitor (startup, after a reset or an OSD change).
    Read(Vec<u8>),
    /// Writes remaining profile settings after a picture mode / link switch settles.
    ApplyProfileRest(Vec<(u8, u16)>),
    /// Tells the UI that the profile settings queued before it have been read.
    ProfileLoaded,
}

struct Scheduled {
    task: Task,
    due: Instant,
}

/// Sends [`UiCmd`]s to the window that owns the settings and wakes its message loop.
#[derive(Clone)]
pub struct UiSink {
    tx: mpsc::Sender<UiCmd>,
    window: isize,
}

impl UiSink {
    pub fn new(tx: mpsc::Sender<UiCmd>, window: isize) -> Self {
        Self { tx, window }
    }

    pub fn send(&self, command: UiCmd) {
        if self.tx.send(command).is_ok() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    self.window as *mut core::ffi::c_void,
                    crate::WM_UI_COMMAND,
                    0,
                    0,
                );
            }
        }
    }
}

struct Worker<L: Link> {
    ddc: MsiDdc<L>,
    cache: HashMap<u8, u16>,
    monitor_name: String,
    last_connector: Option<String>,
    ui: UiSink,
    tasks: VecDeque<Scheduled>,
    /// When each setting was last written by the app (OSD-change reads of these are skipped for a while).
    recent_writes: HashMap<u8, Instant>,
    /// DyDs profiles may be selected with Adaptive-Sync on (firmware 2025-09-20).
    dyds_with_adaptive_sync: bool,
}

impl<L: Link> Worker<L> {
    fn new(ddc: MsiDdc<L>, monitor_name: String, ui: UiSink, table_read: bool) -> Self {
        let last_connector = ddc.link.connector().map(str::to_string);
        let mut worker = Self {
            cache: cache_store::load_settings(&monitor_name),
            ddc,
            monitor_name,
            last_connector,
            ui,
            tasks: VecDeque::new(),
            recent_writes: HashMap::new(),
            dyds_with_adaptive_sync: false,
        };
        worker.queue_reads(&startup_read_keys(table_read), Instant::now());
        worker
    }

    fn sync_connector(&mut self) {
        if let Some(current) = self.ddc.link.connector()
            && self.last_connector.as_deref() != Some(current)
        {
            let updated = current.to_string();
            self.last_connector = Some(updated.clone());
            self.ui.send(UiCmd::ConnectorChanged(updated));
        }
    }

    fn run(&mut self, worker_rx: &mpsc::Receiver<WorkerCmd>) {
        loop {
            // Wait for a command until the next task is due. With no task the wait is unbounded: the worker does no
            // work and uses no CPU until the user does something (no periodic monitor polling).
            let wait = match self.tasks.iter().map(|scheduled| scheduled.due).min() {
                Some(wake) => wake.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)),
                None => Duration::from_secs(3600),
            };
            let received = if self.tasks.is_empty() {
                worker_rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
            } else {
                worker_rx.recv_timeout(wait)
            };
            match received {
                Ok(first_cmd) => {
                    let mut batch = vec![first_cmd];
                    while let Ok(cmd) = worker_rx.try_recv() {
                        batch.push(cmd);
                    }
                    if batch.iter().any(|cmd| matches!(cmd, WorkerCmd::Stop)) {
                        return;
                    }
                    self.handle_batch(batch);
                    self.sync_connector();
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(task) = self.take_due_task() {
                        self.run_task(task);
                        self.sync_connector();
                    }
                }
            }
        }
    }

    /// First task in queue order whose time has come.
    fn take_due_task(&mut self) -> Option<Task> {
        let now = Instant::now();
        let index = self.tasks.iter().position(|scheduled| scheduled.due <= now)?;
        self.tasks.remove(index).map(|scheduled| scheduled.task)
    }

    fn handle_batch(&mut self, batch: Vec<WorkerCmd>) {
        for cmd in collapse_worker_cmds(batch) {
            match cmd {
                WorkerCmd::Set(code, value) => {
                    self.write(code, value);
                    // A refused or failed profile change reads nothing: unlock the profile controls at once.
                    if code == VCP_MODE && !self.tasks.iter().any(|task| task.task == Task::RefreshProfile) {
                        self.ui.send(UiCmd::ProfileLoaded);
                    }
                }
                WorkerCmd::ApplyProfile(values) => self.apply_profile(values),
                WorkerCmd::ReadUsageTime => {
                    if let Some(mins) = read_vcp(&mut self.ddc, VCP_USAGE_TIME) {
                        cache_store::update_snapshot_usage_time(&self.monitor_name, mins);
                        self.ui.send(UiCmd::UsageTimeUpdated(mins));
                    }
                }
                WorkerCmd::CheckOsdChanges => self.check_osd_changes(),
                WorkerCmd::RefreshAll => {
                    self.refresh_info();
                    let now = Instant::now();
                    self.tasks.retain(|scheduled| {
                        !matches!(scheduled.task, Task::Read(_) | Task::RefreshProfile)
                    });
                    self.tasks.push_front(Scheduled { task: Task::RefreshProfile, due: now });
                    self.queue_reads(GLOBAL_SETTING_KEYS, now);
                }
                WorkerCmd::DydsWithAdaptiveSync(allowed) => self.dyds_with_adaptive_sync = allowed,
                WorkerCmd::Stop => return,
            }
        }
    }

    /// Switches Adaptive-Sync off and confirms it (a prerequisite of `feature`); false = the feature write is cancelled.
    fn adaptive_sync_off(&mut self, feature: &str) -> bool {
        match self.ddc.set_vcp(VCP_ADAPTIVE_SYNC, 0) {
            Ok(None) => {
                self.recent_writes.insert(VCP_ADAPTIVE_SYNC, Instant::now());
                self.store(HashMap::from([(VCP_ADAPTIVE_SYNC, 0)]));
                true
            }
            Ok(Some(actual)) => {
                log!("[DDC] Adaptive Sync stays {actual}; {feature} change cancelled");
                self.store(HashMap::from([(VCP_ADAPTIVE_SYNC, actual)]));
                false
            }
            Err(error) => {
                log!("[DDC] Cannot disable Adaptive Sync; {feature} change cancelled: {error}");
                false
            }
        }
    }

    /// Reads the refresh rate and usage time again and sends them to the UI.
    fn refresh_info(&mut self) {
        let hz = read_vcp(&mut self.ddc, VCP_REFRESH_RATE).map(|value| value / 100);
        let usage_mins = read_vcp(&mut self.ddc, VCP_USAGE_TIME);
        if let Some(mins) = usage_mins {
            cache_store::update_snapshot_usage_time(&self.monitor_name, mins);
        }
        self.ui.send(UiCmd::InfoRefreshed { hz, usage_mins });
    }

    /// Sends a write and schedules its read-back.
    fn write(&mut self, code: u8, value: u16) {
        // A newer value replaces the one still waiting for its read-back (and a newer profile its table read),
        // and strips `code` from any pending background `Task::Read` so an old queued read cannot overwrite it.
        for scheduled in &mut self.tasks {
            match &mut scheduled.task {
                Task::Read(keys) => keys.retain(|&k| k != code),
                Task::ApplyProfileRest(pairs) => pairs.retain(|&(k, _)| k != code),
                _ => {}
            }
        }
        self.tasks.retain(|scheduled| match &scheduled.task {
            Task::Verify { code: pending, .. } => *pending != code,
            Task::RefreshProfile => code != VCP_MODE,
            Task::Read(keys) => !keys.is_empty(),
            Task::ProfileLoaded => true,
            Task::ApplyProfileRest(pairs) => !pairs.is_empty(),
        });

        // DyDs profiles need Adaptive-Sync off on firmware older than 2025-09-20.
        if code == VCP_MODE
            && (0x1b..=0x1e).contains(&value)
            && !self.dyds_with_adaptive_sync
            && !self.adaptive_sync_off("DyDs")
        {
            return;
        }

        if let Err(error) = self.ddc.send_vcp(code, value) {
            log!("[DDC] VCP 0x{code:02X} error: {error}");
            return;
        }
        self.recent_writes.insert(code, Instant::now());
        log!("[DDC] write 0x{code:02X} = {value}");

        if is_reset_action(code) {
            if code == VCP_RESET_FACTORY || code == VCP_VENDOR_FACTORY_RESET {
                self.cache = factory_reset_defaults();
                apply_color_temp_cache(&self.monitor_name, &mut self.cache);
                cache_store::clear_color_temp_profile(&self.monitor_name);
                cache_store::save_settings(&self.monitor_name, &self.cache);
            }
            // Read back what the reset really changed, once the monitor has applied it.
            let due = Instant::now() + RESET_SETTLE;
            self.tasks.push_front(Scheduled { task: Task::RefreshProfile, due });
            self.queue_reads(GLOBAL_SETTING_KEYS, due);
            return;
        }

        // Optimistic: the value counts as set; the read-back corrects it if the monitor disagrees.
        self.apply_written(code, value);
        if code == VCP_MODE {
            // A profile change loads that profile's picture settings once the monitor finishes switching (~800 ms).
            let mode_due = Instant::now() + MODE_SETTLE;
            for scheduled in &mut self.tasks {
                if scheduled.due < mode_due {
                    scheduled.due = mode_due;
                }
            }
            self.tasks.push_front(Scheduled { task: Task::RefreshProfile, due: mode_due });
        }

        let is_link_reset = matches!(
            code,
            VCP_ADAPTIVE_SYNC | VCP_ADAPTIVE_SYNC_ALT | VCP_PIP_MODE | VCP_SCREEN_SIZE | VCP_INPUT_SELECT
        );
        if is_link_reset {
            // Mode-switching writes reset the video link for ~1.5-2.0s; postpone background reads until the link settles.
            let min_due = Instant::now() + Duration::from_millis(2000);
            for scheduled in &mut self.tasks {
                if scheduled.due < min_due {
                    scheduled.due = min_due;
                }
            }
        }

        // Settings the monitor changes by itself after this one (e.g. DCR turns local dimming off).
        let dependents = dependent_reads(code);
        if !dependents.is_empty() {
            let dep_due = Instant::now()
                + if is_link_reset {
                    Duration::from_millis(2000)
                } else {
                    DEPENDENT_READ_DELAY
                };
            self.queue_reads(dependents, dep_due);
        }
        if is_verifiable(code) {
            self.tasks.push_front(Scheduled {
                task: Task::Verify { code, value, attempt: 1 },
                due: Instant::now() + VERIFY_DELAY,
            });
        }
    }

    /// Updates the cache after a write (also keeps the color-temperature RGB profiles in sync).
    fn apply_written(&mut self, code: u8, value: u16) {
        self.cache.insert(code, value);
        if let Some(cache_code) = cache_rgb_key_for_vcp_code(code) {
            self.cache.insert(cache_code, value);
        }
        if code == VCP_COLOR_TEMP {
            apply_color_temp_cache(&self.monitor_name, &mut self.cache);
        }
        if is_color_temp_rgb_code(code) {
            persist_active_color_temp_profile(&self.monitor_name, &self.cache);
        }
        cache_store::save_settings(&self.monitor_name, &self.cache);
    }

    /// Applies all profile-eligible settings in `values` that differ from `self.cache`, sequencing mode/link switches cleanly first.
    fn apply_profile(&mut self, values: HashMap<u8, u16>) {
        self.tasks
            .retain(|s| !matches!(s.task, Task::RefreshProfile | Task::ApplyProfileRest(_)));

        let mut changes: Vec<(u8, u16)> = values
            .into_iter()
            .filter(|&(code, val)| is_profile_setting(code) && self.cache.get(&code).copied() != Some(val))
            .collect();
        if changes.is_empty() {
            self.ui.send(UiCmd::ProfileLoaded);
            return;
        }

        // Apply prerequisite/mode switches cleanly in dependency order.
        let priority = |code: u8| -> u8 {
            match code {
                VCP_SCREEN_SIZE => 0,
                VCP_ADAPTIVE_SYNC => 1,
                VCP_PIP_MODE => 2,
                VCP_MODE => 3,
                VCP_DCR | VCP_LOCAL_DIMMING | VCP_HDR | VCP_COLOR_ENHANCE => 4,
                VCP_COLOR_TEMP => 5,
                _ => 6,
            }
        };
        changes.sort_by_key(|&(code, _)| (priority(code), code));

        let mut mode_delay = Duration::ZERO;
        let mut rest: Vec<(u8, u16)> = Vec::new();
        let mut defer_rest = false;

        for (code, val) in changes {
            if defer_rest {
                rest.push((code, val));
                continue;
            }
            if matches!(code, VCP_SCREEN_SIZE | VCP_ADAPTIVE_SYNC | VCP_PIP_MODE | VCP_MODE) {
                self.write(code, val);
                if code == VCP_MODE {
                    self.tasks.retain(|s| !matches!(s.task, Task::RefreshProfile));
                    mode_delay = mode_delay.max(MODE_SETTLE);
                    defer_rest = true;
                } else {
                    mode_delay = mode_delay.max(Duration::from_millis(2000));
                    defer_rest = true;
                }
            } else {
                self.write(code, val);
            }
        }

        if rest.is_empty() {
            self.ui.send(UiCmd::ProfileLoaded);
        } else {
            self.tasks.push_front(Scheduled {
                task: Task::ApplyProfileRest(rest),
                due: Instant::now() + mode_delay,
            });
        }
    }

    fn run_task(&mut self, task: Task) {
        match task {
            Task::Verify { code, value, attempt } => self.verify(code, value, attempt),
            Task::RefreshProfile => self.refresh_profile(),
            Task::Read(keys) => self.read_keys(keys),
            Task::ApplyProfileRest(items) => {
                for (code, val) in items {
                    if self.cache.get(&code).copied() != Some(val) {
                        self.write(code, val);
                    }
                }
                self.ui.send(UiCmd::ProfileLoaded);
            }
            Task::ProfileLoaded => self.ui.send(UiCmd::ProfileLoaded),
        }
    }

    fn verify(&mut self, code: u8, value: u16, attempt: u8) {
        match self.ddc.verify_vcp(code, value) {
            Readback::Confirmed => log!("[DDC] VCP 0x{code:02X} = {value} confirmed"),
            Readback::Unreadable if attempt < VERIFY_ATTEMPTS => self.schedule_verify(code, value, attempt + 1),
            Readback::Unreadable => log!("[DDC] VCP 0x{code:02X} = {value} could not be read back"),
            Readback::Differs(actual) if attempt < VERIFY_ATTEMPTS => {
                // A single write is sometimes lost: send it again once, then only read.
                if attempt == 1 {
                    log!("[DDC] VCP 0x{code:02X} = {value} not confirmed (read {actual}), resending");
                    if let Err(error) = self.ddc.send_vcp(code, value) {
                        log!("[DDC] VCP 0x{code:02X} error: {error}");
                    }
                }
                self.schedule_verify(code, value, attempt + 1);
            }
            Readback::Differs(actual) if UNRELIABLE_READBACK.contains(&code) => {
                log!("[DDC] VCP 0x{code:02X} = {value} written, register reads {actual} (read-back ignored)");
            }
            Readback::Differs(actual) => {
                // The monitor rejected or adjusted the value: keep what it reports and show it.
                log!("[DDC] VCP 0x{code:02X} = {value} not accepted, monitor reports {actual}");
                self.apply_written(code, actual);
                self.ui.send(UiCmd::Corrected(HashMap::from([(code, actual)])));
            }
        }
    }

    fn schedule_verify(&mut self, code: u8, value: u16, attempt: u8) {
        // The last read-back waits longer: some settings take a moment before their register follows.
        let delay = if attempt >= VERIFY_ATTEMPTS { FINAL_VERIFY_DELAY } else { VERIFY_DELAY * 4 };
        self.tasks.push_front(Scheduled { task: Task::Verify { code, value, attempt }, due: Instant::now() + delay });
    }

    /// Reads settings from the monitor and sends the ones that could be read to the UI.
    fn read_keys(&mut self, keys: Vec<u8>) {
        let mut settings = HashMap::new();
        for key in keys {
            // Replies are validated, so every value read is real.
            if let Some(value) = read_vcp(&mut self.ddc, key) {
                settings.insert(key, value);
            }
        }
        self.store(settings);
    }

    /// Reads the active profile number and its table (picture settings).
    ///
    /// Note: on Windows (`dxva2`), entering the `0x02..0x1E -> 0xFE` table stream causes `P275MV PLUS` firmware to
    /// reset `VCP_MODE` (`0x22`) back to `0x01` (`Standard Default`), so we read `VCP_MODE` safely with
    /// `GET 99 -> GET 22 -> GET DF` and read `PROFILE_SETTING_KEYS` individually instead.
    fn refresh_profile(&mut self) {
        if let Some(mode) = read_vcp(&mut self.ddc, VCP_MODE) {
            log!("[DDC] Active profile 0x{mode:02X}");
            self.store(HashMap::from([(VCP_MODE, mode)]));
            self.read_profile_settings(PROFILE_SETTING_KEYS);
        } else {
            log!("[DDC] Profile read failed; reading settings one by one");
            let mut keys = vec![VCP_MODE];
            keys.extend_from_slice(PROFILE_SETTING_KEYS);
            self.read_profile_settings(&keys);
        }
    }

    /// Reads the core profile settings first so controls unlock quickly, then finishes the remaining ones.
    fn read_profile_settings(&mut self, keys: &[u8]) {
        self.tasks.retain(|scheduled| !matches!(scheduled.task, Task::ProfileLoaded));
        let (first, rest) = keys.split_at(keys.len().min(READ_CHUNK));
        let mut front: VecDeque<Scheduled> = VecDeque::new();
        if !first.is_empty() {
            front.push_back(Scheduled { task: Task::Read(first.to_vec()), due: Instant::now() });
        }
        front.push_back(Scheduled { task: Task::ProfileLoaded, due: Instant::now() });
        for task in front.into_iter().rev() {
            self.tasks.push_front(task);
        }
        if !rest.is_empty() {
            self.queue_reads(rest, Instant::now());
        }
    }

    /// Queues reads in chunks at the end of the queue, skipping settings already waiting to be read.
    fn queue_reads(&mut self, keys: &[u8], due: Instant) {
        let queued: HashSet<u8> = self
            .tasks
            .iter()
            .filter_map(|scheduled| match &scheduled.task {
                Task::Read(keys) => Some(keys.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        let missing: Vec<u8> = keys.iter().copied().filter(|key| !queued.contains(key)).collect();
        for chunk in missing.chunks(READ_CHUNK) {
            self.tasks.push_back(Scheduled { task: Task::Read(chunk.to_vec()), due });
        }
    }

    /// Updates the cache and the UI.
    fn store(&mut self, mut settings: HashMap<u8, u16>) {
        if settings.is_empty() {
            return;
        }
        if settings.contains_key(&VCP_COLOR_TEMP) {
            apply_color_temp_cache(&self.monitor_name, &mut settings);
        }
        self.cache.extend(settings.iter().map(|(&code, &value)| (code, value)));
        cache_store::save_settings(&self.monitor_name, &self.cache);
        self.ui.send(UiCmd::Settings(settings));
    }

    /// Detects settings changed with the monitor buttons: `0x02` = 2 means "changed in the OSD" and the plain
    /// register of `0x52` names the last changed code. Writing `0x02 = 1` clears both.
    ///
    /// On Linux this runs every three seconds. Windows asks for no periodic monitor traffic, so it runs when the
    /// settings window is opened and after the refresh button.
    fn check_osd_changes(&mut self) {
        let Ok(flag) = self.ddc.get_vcp(VCP_NEW_CONTROL_VALUE) else {
            return;
        };
        if flag != 2 {
            return;
        }
        let changed = self.ddc.get_active_control().ok();
        if let Err(error) = self.ddc.send_vcp(VCP_NEW_CONTROL_VALUE, 1) {
            log!("[DDC] Cannot clear the OSD change flag: {error}");
        }
        log!("[DDC] Setting changed in the OSD: {changed:02X?}");
        let now = Instant::now();
        // Our own writes also raise the flag; reading such a setting back could show a lagging register value.
        if let Some(code) = changed
            && self.recent_writes.get(&code).is_some_and(|at| at.elapsed() < OWN_WRITE_QUIET)
        {
            return;
        }
        match changed {
            Some(VCP_MODE) => self.tasks.push_back(Scheduled { task: Task::RefreshProfile, due: now }),
            Some(code) if PROFILE_SETTING_KEYS.contains(&code) || GLOBAL_SETTING_KEYS.contains(&code) => {
                // An OSD profile switch alters multiple registers so `0x52` only holds the last one (e.g. `0x14`).
                let mode_changed = read_vcp(&mut self.ddc, VCP_MODE)
                    .is_some_and(|mode| self.cache.get(&VCP_MODE).copied() != Some(mode));
                if mode_changed {
                    self.tasks.push_back(Scheduled { task: Task::RefreshProfile, due: now });
                } else {
                    self.queue_reads(&[code], now);
                }
            }
            _ => {
                self.tasks.push_back(Scheduled { task: Task::RefreshProfile, due: now });
                self.queue_reads(GLOBAL_SETTING_KEYS, now);
            }
        }
    }
}

/// Settings the monitor may change by itself after a write of `code` (OSD rules, observed in the old UI logic).
fn dependent_reads(code: u8) -> &'static [u8] {
    match code {
        VCP_SCREEN_SIZE => &[VCP_ADAPTIVE_SYNC, VCP_DYDS, VCP_DYNAMIC_OD, VCP_MAGNIFIER, VCP_HAWKEYE],
        VCP_ADAPTIVE_SYNC => &[VCP_DYDS, VCP_MAGNIFIER, VCP_HAWKEYE],
        VCP_DYDS => &[VCP_LOCAL_DIMMING, VCP_DCR, VCP_ADAPTIVE_SYNC],
        VCP_LOCAL_DIMMING => &[VCP_DCR],
        // Firmware 2025-09-20: HDR on sets local dimming to High and locks brightness, contrast and DCR.
        VCP_HDR => &[VCP_LOCAL_DIMMING, VCP_DCR, VCP_BRIGHTNESS, VCP_CONTRAST],
        VCP_DCR => &[VCP_BRIGHTNESS, VCP_CONTRAST, VCP_LOCAL_DIMMING],
        VCP_MAGNIFIER => &[VCP_HAWKEYE],
        VCP_HAWKEYE => &[VCP_MAGNIFIER],
        VCP_LED_MODE => &[VCP_LED_COLOR, VCP_LED_STRENGTH, VCP_LED_FRONT_COLOR, VCP_LED_REAR_COLOR],
        VCP_PIP_MODE => &[
            VCP_PIP_SOURCE,
            VCP_PIP_POSITION,
            VCP_PIP_SIZE,
            VCP_AUDIO_SOURCE,
            VCP_DCR,
            VCP_HDR,
            VCP_ADAPTIVE_SYNC,
            VCP_DYDS,
            VCP_DYNAMIC_OD,
            VCP_FPS_COUNTER,
            VCP_CROSSHAIR,
            VCP_STOPWATCH,
            VCP_GAME_TIME,
            VCP_MAGNIFIER,
            VCP_HAWKEYE,
        ],
        VCP_PIP_SWAP => &[VCP_PIP_SOURCE, VCP_INPUT_SELECT, VCP_AUDIO_SOURCE],
        _ => &[],
    }
}

/// Writes after which the monitor changes several settings at once.
fn is_reset_action(code: u8) -> bool {
    RESET_CODES.contains(&code) || code == VCP_VENDOR_FACTORY_RESET || code == VCP_PIP_RESET
}

/// Reads one setting (validated, with retries inside [`MsiDdc::get_vcp`]); `None` when it cannot be read.
fn read_vcp<L: Link>(ddc: &mut MsiDdc<L>, key: u8) -> Option<u16> {
    match ddc.get_vcp(key) {
        Ok(value) => Some(value),
        Err(error) => {
            log!("[DDC] {error}");
            None
        }
    }
}

/// Reads the picture settings of the active color temperature from the cache.
fn apply_color_temp_cache(name: &str, settings: &mut HashMap<u8, u16>) {
    let Some(&color_temp) = settings.get(&VCP_COLOR_TEMP) else {
        return;
    };

    if let Some((red, green, blue)) = builtin_color_temp_rgb(color_temp) {
        settings.insert(VCP_RED, red);
        settings.insert(VCP_GREEN, green);
        settings.insert(VCP_BLUE, blue);
        return;
    }

    if is_user_color_temp(color_temp) {
        for (code, value) in cache_store::load_color_temp_profile(name, color_temp) {
            settings.insert(code, value);
        }
    }
}

fn persist_active_color_temp_profile(name: &str, settings: &HashMap<u8, u16>) {
    let Some(&color_temp) = settings.get(&VCP_COLOR_TEMP) else {
        return;
    };

    if !is_user_color_temp(color_temp) {
        return;
    }

    let mut profile = cache_store::load_color_temp_profile(name, color_temp);
    for code in [VCP_RED, VCP_GREEN, VCP_BLUE] {
        if let Some(&value) = settings.get(&code) {
            profile.insert(code, value);
        }
    }
    cache_store::save_color_temp_profile(name, color_temp, &profile);
}

// ───────────────────────────── connecting ─────────────────────────────

/// Opens a monitor, checks that DDC/CI works and reads its first state.
pub fn connect<L: Link>(
    mut ddc: MsiDdc<L>,
    name: &str,
    resolution: &str,
    connector: &str,
    ui: &UiSink,
) -> Option<(MsiDdc<L>, MonitorInfo, bool)> {
    if !ddc.link.settle() && !ddc.link.settle() {
        log!("[DDC] {connector}: DDC/CI test failed");
        return None;
    }

    log!("[DDC] Monitor ready on {connector}: {name}");
    let cached_snapshot = cache_store::load_snapshot(name);

    // The signal can change between sessions, so the refresh rate is always read (plain, cheap).
    let hz = read_vcp(&mut ddc, VCP_REFRESH_RATE)
        .map(|value| value / 100)
        .or_else(|| cached_snapshot.as_ref().map(|snapshot| snapshot.hz))
        .unwrap_or(0);
    let firmware = if cached_snapshot.is_some() {
        0
    } else {
        read_vcp(&mut ddc, VCP_FIRMWARE).unwrap_or(0)
    };
    let mins = read_vcp(&mut ddc, VCP_USAGE_TIME).unwrap_or(0);

    // Cached values are shown at once; the worker then reads every setting from the monitor.
    ui.send(UiCmd::Progress("Wczytuję zapisane ustawienia...".into()));
    let mut settings = cache_store::load_settings(name);
    ui.send(UiCmd::Progress("Odczytuję profil obrazu...".into()));
    let table_read = match ddc.get_vcp(VCP_MODE) {
        Ok(scene_id) => {
            log!("[DDC] Active profile 0x{scene_id:02X}: reading settings one by one");
            settings.insert(VCP_MODE, scene_id);
            false
        }
        Err(error) => {
            log!("[DDC] Active profile read failed: {}", error);
            false
        }
    };
    apply_color_temp_cache(name, &mut settings);
    cache_store::save_settings(name, &settings);

    let resolution = if resolution.is_empty() {
        cached_snapshot.as_ref().map(|snapshot| snapshot.resolution.clone()).unwrap_or_default()
    } else {
        resolution.to_string()
    };
    let serial_number = cached_snapshot.as_ref().map(|snapshot| snapshot.serial.clone()).unwrap_or_default();
    let firm = cached_snapshot
        .as_ref()
        .map(|snapshot| snapshot.firm.clone())
        .unwrap_or_else(|| format!("v {}.{}.{}", (firmware >> 12) & 0xF, (firmware >> 8) & 0xF, firmware & 0xFF));

    let info = MonitorInfo {
        name: name.to_string(),
        connector: connector.to_string(),
        resolution,
        hz,
        firm,
        usage_mins: mins,
        settings,
    };

    cache_store::save_snapshot(
        name,
        &cache_store::CachedMonitorSnapshot {
            resolution: info.resolution.clone(),
            hz: info.hz,
            serial: serial_number,
            firm: info.firm.clone(),
            usage_mins: info.usage_mins,
        },
    );

    Some((ddc, info, table_read))
}

/// Runs the worker on its own thread: searches for the monitor, connects and serves commands.
pub fn start_worker<F, L>(worker_rx: mpsc::Receiver<WorkerCmd>, ui: UiSink, open: F)
where
    F: Fn(&crate::ddc::DisplayMonitor) -> Option<L> + Send + 'static,
    L: Link + Send + 'static,
{
    thread::Builder::new()
        .name("ddc".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            let mut dyds_with_adaptive_sync = false;
            let connected = connect_with_retry(
                &worker_rx,
                &ui,
                &mut dyds_with_adaptive_sync,
                |attempt| {
                    if attempt == 0 {
                        crate::ddc::enumerate_monitors()
                    } else {
                        crate::ddc::enumerate_monitors_quiet()
                    }
                },
                &open,
                |attempt| {
                    if attempt < 6 {
                        Duration::from_millis(500)
                    } else {
                        Duration::from_secs(2)
                    }
                },
                20,
            );
            let Some((ddc, info, table_read, name)) = connected else {
                return;
            };

            ui.send(UiCmd::MonitorFound(info));
            let mut worker = Worker::new(ddc, name, ui, table_read);
            worker.dyds_with_adaptive_sync = dyds_with_adaptive_sync;
            worker.run(&worker_rx);
        })
        .expect("spawn the monitor thread");
}

fn select_target_monitor(
    monitors: &[crate::ddc::DisplayMonitor],
    cached_name: Option<&str>,
) -> Option<crate::ddc::DisplayMonitor> {
    monitors
        .iter()
        .find(|monitor| cached_name.is_some_and(|cached| monitor.name == cached))
        .or_else(|| monitors.iter().find(|monitor| monitor.name.contains("P275MV")))
        .or_else(|| monitors.iter().find(|monitor| monitor.primary && !monitor.name.starts_with(r"\\.\")))
        .or_else(|| monitors.first())
        .cloned()
}

/// Retries monitor enumeration, opening, and DDC handshake so Windows logon/GPU initialization races
/// don't exit the tray app immediately on startup.
fn connect_with_retry<E, F, L, W>(
    worker_rx: &mpsc::Receiver<WorkerCmd>,
    ui: &UiSink,
    dyds_with_adaptive_sync: &mut bool,
    enumerate: E,
    open: F,
    retry_wait: W,
    max_attempts: usize,
) -> Option<(MsiDdc<L>, MonitorInfo, bool, String)>
where
    E: Fn(usize) -> Vec<crate::ddc::DisplayMonitor>,
    F: Fn(&crate::ddc::DisplayMonitor) -> Option<L>,
    L: Link,
    W: Fn(usize) -> Duration,
{
    ui.send(UiCmd::Progress("Wykrywam monitory...".into()));
    let cached_name = cache_store::load_last_monitor();
    let mut logged_target = false;

    for attempt in 0..max_attempts {
        while let Ok(cmd) = worker_rx.try_recv() {
            match cmd {
                WorkerCmd::Stop => return None,
                WorkerCmd::DydsWithAdaptiveSync(allowed) => *dyds_with_adaptive_sync = allowed,
                _ => {}
            }
        }

        let monitors = enumerate(attempt);
        if let Some(monitor) = select_target_monitor(&monitors, cached_name.as_deref()) {
            if !logged_target {
                log!("[DISPLAY] Target monitor: {} ({})", monitor.name, monitor.connector);
                ui.send(UiCmd::Progress("Szukam monitora...".into()));
                logged_target = true;
            }
            if let Some(link) = open(&monitor)
                && let Some((ddc, info, table_read)) =
                    connect(MsiDdc::new(link), &monitor.name, &monitor.resolution, &monitor.connector, ui)
            {
                cache_store::save_last_monitor(&monitor.name, &monitor.connector);
                return Some((ddc, info, table_read, monitor.name));
            }
        }

        if attempt + 1 < max_attempts {
            match worker_rx.recv_timeout(retry_wait(attempt)) {
                Ok(WorkerCmd::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                Ok(WorkerCmd::DydsWithAdaptiveSync(allowed)) => *dyds_with_adaptive_sync = allowed,
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }

    ui.send(UiCmd::Error("Monitor not found".into()));
    None
}

const _: () = {
    // The DDC/CI frame constants are documented here although `dxva2` builds the frames itself.
    let _ = (DDC_DEST, DDC_SRC, RESET_CODES[0], VCP_RESIZE_UNUSED);
};

/// Placeholder for the unused constant list above.
const VCP_RESIZE_UNUSED: u8 = 0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_route_and_check_write() {
        assert!(!is_verifiable(VCP_MODE));
        assert!(check_write(VCP_MODE, 0).is_err());
        assert!(check_write(VCP_MODE, 26).is_ok());
        assert!(is_custom_profile(26));
        assert!(!is_custom_profile(25));
    }

    #[test]
    fn input_select_values_match_hardware() {
        assert_eq!(values::INPUT_SELECT, [0, 1, 3, 4, 5]);
    }

    #[test]
    fn profile_filter_excludes_inputs_locks_and_system_keys() {
        assert!(is_profile_setting(VCP_MODE));
        assert!(is_profile_setting(VCP_BRIGHTNESS));
        assert!(is_profile_setting(VCP_RED));
        assert!(is_profile_setting(VCP_LOCAL_DIMMING));
        assert!(is_profile_setting(VCP_ADAPTIVE_SYNC));

        for excluded in [
            VCP_INPUT_SOURCE,
            VCP_INPUT_SELECT,
            VCP_OSD_LOCK,
            VCP_BUTTON_LOCK,
            VCP_OSD_LANG,
            VCP_USB_HUB_SOURCE,
            VCP_POWER_SAVING,
        ] {
            assert!(!is_profile_setting(excluded), "0x{excluded:02X} must stay out of profiles");
        }
    }

    #[test]
    fn auto_hdr_profile_never_writes_monitor_hdr() {
        let values = HashMap::from([(VCP_HDR, 1), (VCP_BRIGHTNESS, 50)]);
        let filtered = filter_auto_profile_values(values.clone(), true);
        assert!(!filtered.contains_key(&VCP_HDR));
        assert_eq!(filtered.get(&VCP_BRIGHTNESS), Some(&50));
        assert_eq!(filter_auto_profile_values(values, false).get(&VCP_HDR), Some(&1));
    }
}
