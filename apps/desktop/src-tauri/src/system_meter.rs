use serde::Serialize;
use std::time::{Duration, Instant};
use sysinfo::System;

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemUsage {
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
}

pub struct SystemMeter {
    system: System,
    result: SystemUsage,
    last_read: Instant,
    #[cfg(windows)]
    gpu: Option<GpuMeter>,
}

impl SystemMeter {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        Self {
            system,
            result: SystemUsage::default(),
            last_read: Instant::now(),
            #[cfg(windows)]
            gpu: GpuMeter::open(),
        }
    }

    pub fn read(&mut self) -> SystemUsage {
        if self.last_read.elapsed() >= Duration::from_secs(1) {
            self.system.refresh_cpu_usage();
            self.result.cpu = Some(self.system.global_cpu_usage());
            #[cfg(windows)]
            {
                self.result.gpu = self.gpu.as_ref().and_then(GpuMeter::read);
            }
            self.last_read = Instant::now();
        }
        self.result.clone()
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::{collections::HashMap, mem::size_of, ptr};
    use windows_sys::Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PdhAddEnglishCounterW, PdhCloseQuery,
        PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    };

    // The handles remain owned by this meter, which is serialized by the app-state mutex.
    pub struct GpuMeter {
        query: usize,
        counter: usize,
    }

    impl GpuMeter {
        pub fn open() -> Option<Self> {
            let mut query = ptr::null_mut();
            let mut counter = ptr::null_mut();
            let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0"
                .encode_utf16()
                .collect();
            // The NUL-terminated counter name and the two handle slots are live for these calls.
            unsafe {
                if PdhOpenQueryW(ptr::null(), 0, &mut query) != 0 {
                    return None;
                }
                if PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) != 0 {
                    PdhCloseQuery(query);
                    return None;
                }
                PdhCollectQueryData(query);
            }
            Some(Self {
                query: query as usize,
                counter: counter as usize,
            })
        }

        pub fn read(&self) -> Option<f32> {
            let query = self.query as *mut std::ffi::c_void;
            let counter = self.counter as *mut std::ffi::c_void;
            let mut bytes = 0u32;
            let mut count = 0u32;
            // Windows fills an aligned O/S-owned layout inside storage. Names are read only
            // while that storage remains live, and the requested size is bounded.
            unsafe {
                if PdhCollectQueryData(query) != 0 {
                    return None;
                }
                PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    ptr::null_mut(),
                );
                if bytes == 0 || bytes > 4 * 1024 * 1024 {
                    return None;
                }
                let mut storage = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
                let items = storage.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                if PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut bytes,
                    &mut count,
                    items,
                ) != 0
                {
                    return None;
                }
                if count as usize
                    > storage.len() * size_of::<usize>() / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
                {
                    return None;
                }
                let mut engines = HashMap::<Vec<u16>, f64>::new();
                for item in std::slice::from_raw_parts(items, count as usize) {
                    if item.szName.is_null() || item.FmtValue.CStatus > 1 {
                        continue;
                    }
                    let mut length = 0;
                    while length < 512 && *item.szName.add(length) != 0 {
                        length += 1;
                    }
                    let name = std::slice::from_raw_parts(item.szName, length);
                    let delim: [u16; 6] = [95, 108, 117, 105, 100, 95]; // _luid_
                    let index = name
                        .windows(delim.len())
                        .position(|s| s == delim)
                        .unwrap_or(0);
                    let value = item.FmtValue.Anonymous.doubleValue;
                    if value.is_finite() {
                        *engines.entry(name[index..].to_vec()).or_default() += value;
                    }
                }
                // Busy percent of the most utilized GPU engine across all adapters.
                engines
                    .values()
                    .copied()
                    .reduce(f64::max)
                    .map(|p| p.clamp(0., 100.) as f32)
            }
        }
    }

    impl Drop for GpuMeter {
        fn drop(&mut self) {
            // Only this meter owns the query and its counter.
            unsafe {
                PdhCloseQuery(self.query as *mut std::ffi::c_void);
            }
        }
    }
}

#[cfg(windows)]
use windows_impl::GpuMeter;
