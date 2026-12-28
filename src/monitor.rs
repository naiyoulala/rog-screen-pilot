//! Physical monitor ownership and DDC/CI calls. Only used on the worker thread.
use std::ptr::null_mut;
use windows_sys::Win32::{
    Devices::Display::*,
    Foundation::{LPARAM, RECT},
    Graphics::Gdi::*,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Brightness,
    Contrast,
}
pub const SETTINGS: [Setting; 2] = [Setting::Brightness, Setting::Contrast];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub min: u32,
    pub current: u32,
    pub max: u32,
}
impl Level {
    pub fn percent(self) -> u32 {
        ((self.current - self.min) as f64 * 100.0 / (self.max - self.min) as f64).round() as u32
    }
    pub fn raw(self, value: u32) -> u32 {
        self.min + ((self.max - self.min) as f64 * value.min(100) as f64 / 100.0).round() as u32
    }
}

pub struct Monitor(PHYSICAL_MONITOR);
impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe {
            DestroyPhysicalMonitor(self.0.hPhysicalMonitor);
        }
    }
}

fn wide(bytes: &[u16]) -> String {
    String::from_utf16_lossy(&bytes[..bytes.iter().position(|&x| x == 0).unwrap_or(bytes.len())])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Detection {
    Missing,
    Ambiguous,
    Unavailable,
}

fn is_target(hardware_id: &str, name: &str) -> bool {
    hardware_id
        .split('\\')
        .nth(1)
        .is_some_and(|s| s.eq_ignore_ascii_case("AUS2754"))
        || name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|s| s.eq_ignore_ascii_case("XG27UCS"))
}

unsafe extern "system" fn enumerate(logical: HMONITOR, _: HDC, _: *mut RECT, param: LPARAM) -> i32 {
    // EnumDisplayMonitors is synchronous. The caller owns this list for the whole call.
    let targets = unsafe { &mut *(param as *mut Vec<Result<Monitor, Detection>>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(logical, &mut info.monitorInfo) } == 0 {
        return 1;
    }
    let mut ids = Vec::new();
    let mut dev = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    let mut index = 0;
    while unsafe { EnumDisplayDevicesW(info.szDevice.as_ptr(), index, &mut dev, 0) } != 0 {
        if dev.StateFlags & DISPLAY_DEVICE_ACTIVE != 0 {
            ids.push((wide(&dev.DeviceID), wide(&dev.DeviceString)));
        }
        index += 1;
    }
    if !ids.iter().any(|(id, name)| is_target(id, name)) {
        return 1;
    }
    // Never assume the order of physical monitors in a cloned display group.
    let mut count = 0;
    if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(logical, &mut count) } == 0 || count == 0 {
        targets.push(Err(Detection::Unavailable));
    } else if ids.len() != 1 || count != 1 {
        targets.push(Err(Detection::Ambiguous));
    } else {
        let mut physical = PHYSICAL_MONITOR::default();
        if unsafe { GetPhysicalMonitorsFromHMONITOR(logical, 1, &mut physical) } != 0 {
            targets.push(Ok(Monitor(physical)));
        } else {
            targets.push(Err(Detection::Unavailable));
        }
    }
    1
}

pub fn connect() -> Result<Monitor, Detection> {
    let mut targets: Vec<Result<Monitor, Detection>> = Vec::new();
    if unsafe {
        EnumDisplayMonitors(
            null_mut(),
            std::ptr::null(),
            Some(enumerate),
            &mut targets as *mut _ as isize,
        )
    } == 0
    {
        return Err(Detection::Unavailable);
    }
    match targets.len() {
        0 => Err(Detection::Missing),
        1 => targets.pop().unwrap(),
        _ => Err(Detection::Ambiguous),
    }
}

pub trait DisplayControl {
    fn read(&self, setting: Setting) -> Option<Level>;
    fn write(&self, setting: Setting, level: Level, percent: u32) -> bool;
}

impl DisplayControl for Monitor {
    fn read(&self, setting: Setting) -> Option<Level> {
        let (mut min, mut current, mut max) = (0, 0, 0);
        let get = match setting {
            Setting::Brightness => GetMonitorBrightness,
            Setting::Contrast => GetMonitorContrast,
        };
        let ok = unsafe { get(self.0.hPhysicalMonitor, &mut min, &mut current, &mut max) };
        (ok != 0 && min < max && (min..=max).contains(&current)).then_some(Level {
            min,
            current,
            max,
        })
    }

    fn write(&self, setting: Setting, level: Level, percent: u32) -> bool {
        let set = match setting {
            Setting::Brightness => SetMonitorBrightness,
            Setting::Contrast => SetMonitorContrast,
        };
        unsafe { set(self.0.hPhysicalMonitor, level.raw(percent)) != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn match_exact_model_only() {
        assert!(is_target(r"MONITOR\AUS2754\something", "Generic PnP"));
        assert!(is_target("", "ROG XG27UCS"));
        assert!(!is_target(r"MONITOR\BOE0D5E\abc", "NE160QDM-NYL"));
        assert!(!is_target(r"MONITOR\AUS27540", "XG27UCS2"));
    }
    #[test]
    fn normalize_nonstandard_range() {
        let l = Level {
            min: 10,
            max: 210,
            current: 70,
        };
        assert_eq!(l.percent(), 30);
        assert_eq!([0, 30, 100, 101].map(|v| l.raw(v)), [10, 70, 210, 210]);
    }
}
