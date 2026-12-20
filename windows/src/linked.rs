//! Linked displays: the brightness slider of the app also sets the brightness of the laptop's built-in display, like
//! on Linux (`backlight.rs` there). Windows exposes that backlight through WMI (`root\WMI`,
//! `WmiMonitorBrightnessMethods.WmiSetBrightness`); only internal panels have it, external monitors do not.
//!
//! WMI is COM, so everything runs on one background thread: it lists the panels once at the start and then takes the
//! newest brightness from a channel (older values waiting in the channel are skipped, a slider move sends many).

use std::sync::{OnceLock, mpsc};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, EOAC_NONE,
    RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::{
    IEnumWbemClassObject, IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE, WBEM_INFINITE, WbemLocator,
};
use windows::core::{BSTR, w};

use crate::app::App;

/// A built-in display: the WMI instance name (stored in the settings) and the object path of its methods.
struct Panel {
    name: String,
    path: BSTR,
}

static SENDER: OnceLock<mpsc::Sender<u16>> = OnceLock::new();
/// Instance names of the built-in displays, known once the thread has listed them.
static PANELS: OnceLock<Vec<String>> = OnceLock::new();

/// Built-in displays found at the start (empty while they are being listed, and on a desktop computer).
pub fn panels() -> &'static [String] {
    PANELS.get().map_or(&[], Vec::as_slice)
}

/// Starts the thread that lists the built-in displays and sets their brightness.
pub fn start(app: &App) {
    let (tx, rx) = mpsc::channel::<u16>();
    if SENDER.set(tx).is_err() {
        return;
    }
    let host = app.host as isize;
    let _ = std::thread::Builder::new().name("linked".into()).stack_size(256 * 1024).spawn(move || {
        let notify_ready = || unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                host as windows_sys::Win32::Foundation::HWND,
                crate::WM_LINKED_READY,
                0,
                0,
            );
        };
        let wmi = match Wmi::connect() {
            Ok(wmi) => wmi,
            Err(error) => {
                log!("[LINKED] WMI not available: {error}");
                let _ = PANELS.set(Vec::new());
                notify_ready();
                return;
            }
        };
        let panels = wmi.panels().unwrap_or_else(|error| {
            log!("[LINKED] no built-in display: {error}");
            Vec::new()
        });
        log!("[LINKED] built-in displays: {:?}", panels.iter().map(|panel| &panel.name).collect::<Vec<_>>());
        let _ = PANELS.set(panels.iter().map(|panel| panel.name.clone()).collect());
        notify_ready();
        if panels.is_empty() {
            return;
        }
        while let Ok(mut percent) = rx.recv() {
            // Only the newest value matters.
            while let Ok(newer) = rx.try_recv() {
                percent = newer;
            }
            let linked = LINKED.get().map(|names| names.lock().map(|names| names.clone()).unwrap_or_default());
            for panel in panels.iter().filter(|panel| linked.as_ref().is_some_and(|names| names.contains(&panel.name))) {
                if let Err(error) = wmi.set_brightness(&panel.path, percent) {
                    log!("[LINKED] brightness of {} not set: {error}", panel.name);
                }
            }
        }
    });
}

/// Names of the linked panels, copied from the settings for the thread.
static LINKED: OnceLock<std::sync::Mutex<Vec<String>>> = OnceLock::new();

/// Tells the thread which panels are linked (after the start and after a change in Preferences).
pub fn sync(app: &App) {
    let names = LINKED.get_or_init(Default::default);
    if let Ok(mut names) = names.lock() {
        *names = app.settings.linked_backlights.clone();
    }
}

/// Sends the monitor brightness to the linked displays chosen in the settings.
pub fn follow(app: &App, percent: u16) {
    if app.settings.linked_backlights.is_empty() {
        return;
    }
    if let Some(sender) = SENDER.get() {
        let _ = sender.send(percent.min(100));
    }
}

struct Wmi {
    services: IWbemServices,
}

impl Wmi {
    fn connect() -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let services = locator.ConnectServer(
                &BSTR::from(r"ROOT\WMI"),
                &BSTR::new(),
                &BSTR::new(),
                &BSTR::new(),
                0,
                &BSTR::new(),
                None,
            )?;
            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                None,
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )?;
            Ok(Self { services })
        }
    }

    /// Instances of `WmiMonitorBrightnessMethods` that are active (one per built-in display).
    fn panels(&self) -> windows::core::Result<Vec<Panel>> {
        let mut panels = Vec::new();
        unsafe {
            let objects: IEnumWbemClassObject = self.services.ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from("SELECT * FROM WmiMonitorBrightnessMethods"),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )?;
            loop {
                let mut row: [Option<IWbemClassObject>; 1] = [None];
                let mut returned = 0u32;
                objects.Next(WBEM_INFINITE, &mut row, &mut returned).ok()?;
                let Some(object) = row[0].take().filter(|_| returned == 1) else { break };
                let active = property(&object, w!("Active")).and_then(|value| bool::try_from(&value).ok());
                let name = property(&object, w!("InstanceName")).and_then(|value| BSTR::try_from(&value).ok());
                let path = property(&object, w!("__PATH")).and_then(|value| BSTR::try_from(&value).ok());
                if let (Some(name), Some(path)) = (name, path)
                    && active != Some(false)
                {
                    panels.push(Panel { name: name.to_string(), path });
                }
            }
        }
        Ok(panels)
    }

    /// `WmiSetBrightness(Timeout = 0, Brightness = percent)` on one panel.
    fn set_brightness(&self, path: &BSTR, percent: u16) -> windows::core::Result<()> {
        unsafe {
            let mut class: Option<IWbemClassObject> = None;
            self.services.GetObject(
                &BSTR::from("WmiMonitorBrightnessMethods"),
                WBEM_GENERIC_FLAG_TYPE(0),
                None,
                Some(&mut class),
                None,
            )?;
            let class = class.ok_or_else(windows::core::Error::empty)?;
            let mut signature: Option<IWbemClassObject> = None;
            class.GetMethod(w!("WmiSetBrightness"), 0, &mut signature, std::ptr::null_mut())?;
            let parameters = signature.ok_or_else(windows::core::Error::empty)?.SpawnInstance(0)?;
            // uint32 travels as VT_I4 and uint8 as VT_UI1 (the types WMI expects from automation clients).
            parameters.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)?;
            parameters.Put(w!("Brightness"), 0, &VARIANT::from(percent.min(100) as u8), 0)?;
            self.services.ExecMethod(
                path,
                &BSTR::from("WmiSetBrightness"),
                WBEM_GENERIC_FLAG_TYPE(0),
                None,
                &parameters,
                None,
                None,
            )
        }
    }
}

fn property(object: &IWbemClassObject, name: windows::core::PCWSTR) -> Option<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { object.Get(name, 0, &mut value, None, None).ok()? };
    Some(value)
}
