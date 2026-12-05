//! The graphics card through NVML, the library that comes with NVIDIA's driver
//! (`nvml.dll`). It is loaded when needed and its absence (another brand of
//! card) is not an error: there are just no GPU figures.

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use purifex_domain::sample::GpuSample;
use windows::core::{s, HSTRING};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_FLAGS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
    LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

type Device = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: u32,
    memory: u32,
}

const CLOCK_GRAPHICS: u32 = 0;
const TEMPERATURE_GPU: u32 = 0;

/// The slow readings (temperature, throttling) are taken every this many
/// samples and held in between: heat and power limits last for seconds, and
/// the driver takes ~20 ms to answer the throttling one.
const SLOW_EVERY: u32 = 5;

type UtilizationFn = unsafe extern "C" fn(Device, *mut Utilization) -> i32;
type ReadU32Fn = unsafe extern "C" fn(Device, *mut u32) -> i32;
type ReadClockFn = unsafe extern "C" fn(Device, u32, *mut u32) -> i32;
type ReadU64Fn = unsafe extern "C" fn(Device, *mut u64) -> i32;
type InitFn = unsafe extern "C" fn() -> i32;
type ByIndexFn = unsafe extern "C" fn(u32, *mut Device) -> i32;

/// A place to look for NVML, and where Windows may look for it and for what it needs.
/// Never the folder of Purifex nor the `PATH`: another program can write there, and Purifex
/// may be running with administrator rights.
struct Place {
    library: PathBuf,
    search: LOAD_LIBRARY_FLAGS,
}

/// Where the drivers of NVIDIA put it: the new ones in `System32`, the old ones in their
/// own folder under the programs.
fn places(programs: Option<&Path>) -> Vec<Place> {
    let system = Place {
        library: PathBuf::from("nvml.dll"),
        search: LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    let own = programs.map(|folder| Place {
        library: folder.join(r"NVIDIA Corporation\NVSMI\nvml.dll"),
        search: LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
    });
    std::iter::once(system).chain(own).collect()
}

/// The folder of the programs, as Windows says it (the variable of the environment can be
/// changed by the user).
fn programs_folder() -> Option<PathBuf> {
    // SAFETY: a known folder of Windows, no token; the string returned is ours to free.
    let found = unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None) };
    let found = found.ok()?;
    // SAFETY: a NUL-ended string that Windows has just returned.
    let folder = unsafe { found.to_string() }.ok().map(PathBuf::from);
    // SAFETY: allocated by SHGetKnownFolderPath and not used after this.
    unsafe { CoTaskMemFree(Some(found.0 as *const c_void)) };
    folder
}

pub struct Nvml {
    device: Device,
    max_clock_mhz: u32,
    reads: u32,
    slow: (u32, u64),
    utilization: UtilizationFn,
    temperature: ReadClockFn,
    clock: ReadClockFn,
    power: ReadU32Fn,
    throttle: ReadU64Fn,
}

macro_rules! symbol {
    ($lib:expr, $name:expr, $ty:ty) => {{
        // SAFETY: the library is loaded; the type it is cast to is NVML's
        // documented signature for that name.
        let found = unsafe { GetProcAddress($lib, $name) }?;
        unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(found) }
    }};
}

impl Nvml {
    /// Loads NVML and opens the first card, or `None` if there is none.
    pub fn open() -> Option<Self> {
        let lib = places(programs_folder().as_deref())
            .into_iter()
            .find_map(|place| {
                let library = HSTRING::from(place.library.as_os_str());
                // SAFETY: a valid wide string that lives through the call.
                unsafe { LoadLibraryExW(&library, None, place.search) }.ok()
            })?;
        Self::bind(lib)
    }

    fn bind(lib: HMODULE) -> Option<Self> {
        let init = symbol!(lib, s!("nvmlInit_v2"), InitFn);
        let by_index = symbol!(lib, s!("nvmlDeviceGetHandleByIndex_v2"), ByIndexFn);
        let utilization = symbol!(lib, s!("nvmlDeviceGetUtilizationRates"), UtilizationFn);
        let temperature = symbol!(lib, s!("nvmlDeviceGetTemperature"), ReadClockFn);
        let clock = symbol!(lib, s!("nvmlDeviceGetClockInfo"), ReadClockFn);
        let max_clock = symbol!(lib, s!("nvmlDeviceGetMaxClockInfo"), ReadClockFn);
        let power = symbol!(lib, s!("nvmlDeviceGetPowerUsage"), ReadU32Fn);
        let throttle = symbol!(
            lib,
            s!("nvmlDeviceGetCurrentClocksThrottleReasons"),
            ReadU64Fn
        );
        let mut device: Device = std::ptr::null_mut();
        // SAFETY: documented calls, with a live output.
        let opened = unsafe { init() == 0 && by_index(0, &mut device) == 0 };
        if !opened {
            return None;
        }
        // It never changes: read once.
        let mut max_clock_mhz = 0u32;
        // SAFETY: a documented call on an open device, with a live output.
        unsafe { max_clock(device, CLOCK_GRAPHICS, &mut max_clock_mhz) };
        Some(Self {
            device,
            max_clock_mhz,
            reads: 0,
            slow: (0, 0),
            utilization,
            temperature,
            clock,
            power,
            throttle,
        })
    }

    /// One reading. The use of the card is required; the rest are zero if the
    /// driver does not answer them.
    pub fn read(&mut self) -> Option<GpuSample> {
        let mut util = Utilization::default();
        let (mut clock, mut power) = (0u32, 0u32);
        // SAFETY: documented calls on an open device, each with a live output.
        unsafe {
            if (self.utilization)(self.device, &mut util) != 0 {
                return None;
            }
            (self.clock)(self.device, CLOCK_GRAPHICS, &mut clock);
            (self.power)(self.device, &mut power);
            if self.reads.is_multiple_of(SLOW_EVERY) {
                let (mut temp, mut throttle) = (0u32, 0u64);
                (self.temperature)(self.device, TEMPERATURE_GPU, &mut temp);
                (self.throttle)(self.device, &mut throttle);
                self.slow = (temp, throttle);
            }
        }
        self.reads = self.reads.wrapping_add(1);
        Some(GpuSample {
            util: util.gpu as f32,
            memory_util: util.memory as f32,
            temp_c: self.slow.0,
            clock_mhz: clock,
            max_clock_mhz: self.max_clock_mhz,
            power_w: power as f32 / 1000.0,
            throttle: self.slow.1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvml_is_never_looked_for_by_its_name_alone_nor_in_the_path() {
        let programs = programs_folder().expect("Windows says where the programs are");
        assert!(programs.is_absolute());
        let places = places(Some(&programs));
        assert_eq!(places.len(), 2);
        for place in places {
            assert!(place.search.contains(LOAD_LIBRARY_SEARCH_SYSTEM32));
            assert_eq!(
                place.search.contains(LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR),
                place.library.is_absolute(),
                "{}",
                place.library.display()
            );
        }
    }
}
