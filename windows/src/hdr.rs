//! Shared Windows DisplayConfig HDR support for Titan Control and the launch helper.
//!
//! Selects only the intended Titan display and supports both the Windows 11 24H2+ HDR API and the classic
//! advanced-color fallback. No application state or UI dependencies are kept here.

use std::{
    collections::HashSet,
    ffi::c_void,
    mem, ptr,
    sync::atomic::{AtomicI32, Ordering},
};

use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, PostMessageW, HWND_BROADCAST, SM_CXSCREEN, SM_CYSCREEN, WM_DISPLAYCHANGE,
};

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDisplayConfigBufferSizes(flags: u32, num_paths: *mut u32, num_modes: *mut u32) -> i32;
    fn QueryDisplayConfig(
        flags: u32,
        num_paths: *mut u32,
        paths: *mut DisplayConfigPathInfo,
        num_modes: *mut u32,
        modes: *mut DisplayConfigModeInfo,
        current_topology_id: *mut c_void,
    ) -> i32;
    fn DisplayConfigGetDeviceInfo(packet: *mut c_void) -> i32;
    fn DisplayConfigSetDeviceInfo(packet: *const c_void) -> i32;
}

const QDC_ONLY_ACTIVE_PATHS: u32 = 0x0000_0002;
const ERROR_SUCCESS_CODE: i32 = 0;
const ERROR_INSUFFICIENT_BUFFER_CODE: i32 = 122;
const ERROR_NOT_SUPPORTED_CODE: i32 = 50;
const ERROR_INVALID_PARAMETER_CODE: i32 = 87;
const DC_GET_SOURCE_NAME: i32 = 1;
const DC_GET_TARGET_NAME: i32 = 2;
const DC_GET_ADVANCED_COLOR_INFO: i32 = 9;
const DC_SET_ADVANCED_COLOR_STATE: i32 = 10;
const DC_GET_ADVANCED_COLOR_INFO_2: i32 = 15;
const DC_SET_HDR_STATE: i32 = 16;

static HDR_API_MODE: AtomicI32 = AtomicI32::new(-1); // -1 unknown, 0 legacy, 1 Win11 24H2+

#[repr(C)]
#[derive(Clone, Copy)]
struct Luid {
    low_part: u32,
    high_part: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayConfigDeviceInfoHeader {
    kind: i32,
    size: u32,
    adapter_id: Luid,
    id: u32,
}

#[repr(C)]
struct DisplayConfigGetAdvancedColorInfo {
    header: DisplayConfigDeviceInfoHeader,
    value: u32,
    color_encoding: i32,
    bits_per_color_channel: u32,
}

#[repr(C)]
struct DisplayConfigGetAdvancedColorInfo2 {
    header: DisplayConfigDeviceInfoHeader,
    value: u32,
    color_encoding: i32,
    bits_per_color_channel: u32,
    active_color_mode: i32,
}

#[repr(C)]
struct DisplayConfigSetAdvancedColorState {
    header: DisplayConfigDeviceInfoHeader,
    enable_advanced_color: u32,
}

#[repr(C)]
struct DisplayConfigSetHdrState {
    header: DisplayConfigDeviceInfoHeader,
    value: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayConfigPathSourceInfo {
    adapter_id: Luid,
    id: u32,
    mode_info_idx: u32,
    status_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayConfigPathTargetInfo {
    adapter_id: Luid,
    id: u32,
    mode_info_idx: u32,
    output_technology: u32,
    rotation: u32,
    scaling: u32,
    refresh_rate_num: u32,
    refresh_rate_den: u32,
    scan_line_ordering: u32,
    target_available: i32,
    status_flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayConfigPathInfo {
    source_info: DisplayConfigPathSourceInfo,
    target_info: DisplayConfigPathTargetInfo,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayConfigModeInfo {
    info_type: u32,
    id: u32,
    adapter_id: Luid,
    union_words: [u64; 6],
}

#[repr(C)]
struct DisplayConfigSourceDeviceName {
    header: DisplayConfigDeviceInfoHeader,
    view_gdi_device_name: [u16; 32],
}

#[repr(C)]
struct DisplayConfigTargetDeviceName {
    header: DisplayConfigDeviceInfoHeader,
    flags: u32,
    output_technology: u32,
    edid_manufacture_id: u16,
    edid_product_code_id: u16,
    connector_instance: u32,
    monitor_friendly_device_name: [u16; 64],
    monitor_device_path: [u16; 128],
}

fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

fn is_win11_24h2_or_newer() -> bool {
    let mut info: windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW = unsafe { mem::zeroed() };
    info.dwOSVersionInfoSize = mem::size_of_val(&info) as u32;
    unsafe {
        if windows_sys::Win32::System::SystemInformation::GetVersionExW(&mut info) != 0 {
            return info.dwBuildNumber >= 26100;
        }
    }
    true
}

fn query_active_paths() -> Result<(Vec<DisplayConfigPathInfo>, Vec<DisplayConfigModeInfo>), i32> {
    let mut last_err = 0;
    for _ in 0..3 {
        let mut path_count = 0u32;
        let mut mode_count = 0u32;
        let rc = unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count) };
        if rc != ERROR_SUCCESS_CODE {
            return Err(rc);
        }
        let mut paths = vec![unsafe { mem::zeroed::<DisplayConfigPathInfo>() }; path_count as usize];
        let mut modes = vec![unsafe { mem::zeroed::<DisplayConfigModeInfo>() }; mode_count as usize];
        let rc = unsafe {
            QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                ptr::null_mut(),
            )
        };
        if rc == ERROR_SUCCESS_CODE {
            paths.truncate(path_count as usize);
            modes.truncate(mode_count as usize);
            return Ok((paths, modes));
        }
        last_err = rc;
        if rc != ERROR_INSUFFICIENT_BUFFER_CODE {
            return Err(rc);
        }
    }
    Err(last_err)
}

fn source_gdi_name(path: &DisplayConfigPathInfo) -> String {
    let mut req: DisplayConfigSourceDeviceName = unsafe { mem::zeroed() };
    req.header = DisplayConfigDeviceInfoHeader {
        kind: DC_GET_SOURCE_NAME,
        size: mem::size_of::<DisplayConfigSourceDeviceName>() as u32,
        adapter_id: path.source_info.adapter_id,
        id: path.source_info.id,
    };
    let rc = unsafe { DisplayConfigGetDeviceInfo(&mut req as *mut _ as *mut c_void) };
    if rc == ERROR_SUCCESS_CODE {
        from_wide(&req.view_gdi_device_name)
    } else {
        String::new()
    }
}

fn target_info_names(adapter_id: Luid, target_id: u32) -> (String, String) {
    let mut req: DisplayConfigTargetDeviceName = unsafe { mem::zeroed() };
    req.header = DisplayConfigDeviceInfoHeader {
        kind: DC_GET_TARGET_NAME,
        size: mem::size_of::<DisplayConfigTargetDeviceName>() as u32,
        adapter_id,
        id: target_id,
    };
    let rc = unsafe { DisplayConfigGetDeviceInfo(&mut req as *mut _ as *mut c_void) };
    if rc == ERROR_SUCCESS_CODE {
        (
            from_wide(&req.monitor_friendly_device_name),
            from_wide(&req.monitor_device_path),
        )
    } else {
        (String::new(), String::new())
    }
}

fn is_target_titan(adapter_id: Luid, target_id: u32) -> bool {
    let (friendly, path) = target_info_names(adapter_id, target_id);
    let f_up = friendly.to_ascii_uppercase();
    let p_up = path.to_ascii_uppercase();
    f_up.contains("P275MV") || p_up.contains("LHC907D")
}

fn try_get_hdr_state(adapter_id: Luid, target_id: u32) -> Option<(bool, bool, bool)> {
    let api_mode = HDR_API_MODE.load(Ordering::Relaxed);
    if api_mode != 0 {
        let mut info2: DisplayConfigGetAdvancedColorInfo2 = unsafe { mem::zeroed() };
        info2.header = DisplayConfigDeviceInfoHeader {
            kind: DC_GET_ADVANCED_COLOR_INFO_2,
            size: mem::size_of::<DisplayConfigGetAdvancedColorInfo2>() as u32,
            adapter_id,
            id: target_id,
        };
        let rc = unsafe { DisplayConfigGetDeviceInfo(&mut info2 as *mut _ as *mut c_void) };
        if rc == ERROR_SUCCESS_CODE {
            HDR_API_MODE.store(1, Ordering::Relaxed);
            let supported = (info2.value & 0x10) != 0;
            let enabled = supported && ((info2.value & 0x20) != 0 || info2.active_color_mode == 2);
            return Some((supported, enabled, true));
        }
        if api_mode == -1
            && (rc == ERROR_INVALID_PARAMETER_CODE || rc == ERROR_NOT_SUPPORTED_CODE)
            && !is_win11_24h2_or_newer()
        {
            HDR_API_MODE.store(0, Ordering::Relaxed);
        }
        if HDR_API_MODE.load(Ordering::Relaxed) == 1 {
            return None;
        }
    }

    let mut info: DisplayConfigGetAdvancedColorInfo = unsafe { mem::zeroed() };
    info.header = DisplayConfigDeviceInfoHeader {
        kind: DC_GET_ADVANCED_COLOR_INFO,
        size: mem::size_of::<DisplayConfigGetAdvancedColorInfo>() as u32,
        adapter_id,
        id: target_id,
    };
    let rc = unsafe { DisplayConfigGetDeviceInfo(&mut info as *mut _ as *mut c_void) };
    if rc != ERROR_SUCCESS_CODE {
        return None;
    }
    let supported = (info.value & 0x1) != 0;
    let enabled = supported && (info.value & 0x2) != 0;
    Some((supported, enabled, false))
}

type TargetKey = (u32, i32, u32);

struct PathMatch {
    source_name: String,
    target_key: TargetKey,
    titan: bool,
}

/// Selects only the intended Titan target. A connector can be renumbered by Windows, so Titan paths are a fallback,
/// but another HDR-capable monitor is never a fallback. If multiple physical targets match, selection fails closed.
fn select_path_matches(matches: &[PathMatch], connector: Option<&str>) -> Vec<usize> {
    let titan: Vec<usize> = matches
        .iter()
        .enumerate()
        .filter(|(_, path)| path.titan)
        .map(|(index, _)| index)
        .collect();
    let candidates = if let Some(conn) = connector.filter(|connector| !connector.is_empty()) {
        let by_conn: Vec<usize> = matches
            .iter()
            .enumerate()
            .filter(|(_, path)| path.titan && path.source_name.eq_ignore_ascii_case(conn))
            .map(|(index, _)| index)
            .collect();
        if by_conn.is_empty() { titan } else { by_conn }
    } else {
        titan
    };
    let Some(&first) = candidates.first() else {
        return Vec::new();
    };
    let target = matches[first].target_key;
    if candidates.iter().any(|&index| matches[index].target_key != target) {
        return Vec::new();
    }
    candidates
}

fn matching_paths<'a>(
    paths: &'a [DisplayConfigPathInfo],
    _modes: &[DisplayConfigModeInfo],
    connector: Option<&str>,
) -> Vec<&'a DisplayConfigPathInfo> {
    let matches: Vec<PathMatch> = paths
        .iter()
        .map(|path| PathMatch {
            source_name: source_gdi_name(path),
            target_key: (
                path.target_info.adapter_id.low_part,
                path.target_info.adapter_id.high_part,
                path.target_info.id,
            ),
            titan: is_target_titan(path.target_info.adapter_id, path.target_info.id),
        })
        .collect();
    select_path_matches(&matches, connector)
        .into_iter()
        .map(|index| &paths[index])
        .collect()
}

/// Queries whether HDR is supported and currently enabled on the target monitor.
pub fn query_hdr(connector: Option<&str>) -> Option<(bool, bool)> {
    let (paths, modes) = query_active_paths().ok()?;
    for path in matching_paths(&paths, &modes, connector) {
        if let Some((supported, enabled, _)) = try_get_hdr_state(path.target_info.adapter_id, path.target_info.id) {
            return Some((supported, enabled));
        }
    }
    None
}

/// Enables or disables Windows HDR on the target monitor via DisplayConfig.
pub fn set_hdr(connector: Option<&str>, enable: bool) -> Result<(), String> {
    let (paths, modes) = query_active_paths().map_err(|rc| format!("QueryDisplayConfig failed ({rc})"))?;
    let mut switched_any = false;
    let mut already_in_state = false;
    let mut last_error = None;
    let mut seen_targets = HashSet::new();

    for path in matching_paths(&paths, &modes, connector) {
        let key = (
            path.target_info.adapter_id.low_part,
            path.target_info.adapter_id.high_part,
            path.target_info.id,
        );
        if !seen_targets.insert(key) {
            continue;
        }
        let Some((supported, current_enabled, use_new_api)) =
            try_get_hdr_state(path.target_info.adapter_id, path.target_info.id)
        else {
            continue;
        };
        if !supported {
            continue;
        }
        if current_enabled == enable {
            already_in_state = true;
            continue;
        }
        let rc = if use_new_api {
            let pkt = DisplayConfigSetHdrState {
                header: DisplayConfigDeviceInfoHeader {
                    kind: DC_SET_HDR_STATE,
                    size: mem::size_of::<DisplayConfigSetHdrState>() as u32,
                    adapter_id: path.target_info.adapter_id,
                    id: path.target_info.id,
                },
                value: u32::from(enable),
            };
            unsafe { DisplayConfigSetDeviceInfo(&pkt as *const _ as *const c_void) }
        } else {
            let pkt = DisplayConfigSetAdvancedColorState {
                header: DisplayConfigDeviceInfoHeader {
                    kind: DC_SET_ADVANCED_COLOR_STATE,
                    size: mem::size_of::<DisplayConfigSetAdvancedColorState>() as u32,
                    adapter_id: path.target_info.adapter_id,
                    id: path.target_info.id,
                },
                enable_advanced_color: u32::from(enable),
            };
            unsafe { DisplayConfigSetDeviceInfo(&pkt as *const _ as *const c_void) }
        };
        if rc == ERROR_SUCCESS_CODE {
            switched_any = true;
        } else {
            last_error = Some(format!("DisplayConfigSetDeviceInfo failed ({rc})"));
        }
    }

    if switched_any {
        broadcast_display_change();
        Ok(())
    } else if already_in_state {
        Ok(())
    } else {
        Err(last_error.unwrap_or_else(|| "No unique Titan target display found".to_string()))
    }
}

fn broadcast_display_change() {
    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN) & 0xFFFF;
        let height = GetSystemMetrics(SM_CYSCREEN) & 0xFFFF;
        let lparam = ((height as isize) << 16) | (width as isize);
        PostMessageW(HWND_BROADCAST, WM_DISPLAYCHANGE, 32, lparam);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path_match(source: &str, target: u32, titan: bool) -> PathMatch {
        PathMatch {
            source_name: source.to_string(),
            target_key: (0, 0, target),
            titan,
        }
    }

    #[test]
    fn hdr_selection_never_falls_back_to_another_monitor() {
        let matches = vec![
            path_match("DISPLAY1", 1, false),
            path_match("DISPLAY1", 2, true),
            path_match("DISPLAY2", 3, true),
        ];
        assert_eq!(select_path_matches(&matches, Some("DISPLAY1")), vec![1]);
        assert_eq!(select_path_matches(&matches, Some("DISPLAY2")), vec![2]);
        assert!(select_path_matches(&matches, Some("DISPLAY3")).is_empty());

        let only_other = vec![path_match("DISPLAY1", 1, false)];
        assert!(select_path_matches(&only_other, Some("DISPLAY1")).is_empty());
        assert!(select_path_matches(&only_other, None).is_empty());

        let renumbered = vec![
            path_match("DISPLAY1", 1, false),
            path_match("DISPLAY2", 2, true),
        ];
        assert_eq!(select_path_matches(&renumbered, Some("DISPLAY1")), vec![1]);
    }

    #[test]
    fn hdr_selection_allows_only_one_physical_target() {
        let multiple_targets = vec![
            path_match("DISPLAY1", 1, true),
            path_match("DISPLAY2", 2, true),
        ];
        assert!(select_path_matches(&multiple_targets, None).is_empty());

        let duplicate_paths = vec![
            path_match("DISPLAY1", 1, true),
            path_match("DISPLAY2", 1, true),
        ];
        assert_eq!(select_path_matches(&duplicate_paths, None), vec![0, 1]);
    }

    #[test]
    fn abi_struct_sizes_match_windows_displayconfig() {
        assert_eq!(mem::size_of::<DisplayConfigDeviceInfoHeader>(), 20);
        assert_eq!(mem::size_of::<DisplayConfigGetAdvancedColorInfo>(), 32);
        assert_eq!(mem::size_of::<DisplayConfigGetAdvancedColorInfo2>(), 36);
        assert_eq!(mem::size_of::<DisplayConfigSetAdvancedColorState>(), 24);
        assert_eq!(mem::size_of::<DisplayConfigSetHdrState>(), 24);
        assert_eq!(mem::size_of::<DisplayConfigPathInfo>(), 72);
        assert_eq!(mem::size_of::<DisplayConfigModeInfo>(), 64);
        assert_eq!(mem::size_of::<DisplayConfigSourceDeviceName>(), 84);
        assert_eq!(mem::size_of::<DisplayConfigTargetDeviceName>(), 420);
    }

    #[test]
    fn query_hdr_does_not_panic() {
        let _ = query_hdr(None);
    }
}
