use crate::browser::UserEvent;
use std::sync::mpsc::{self, SyncSender};
use tao::event_loop::EventLoopProxy;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub cpu: Option<f64>,
    pub ram: Option<u64>,
    pub ram_private: bool,
    pub working_set: Option<u64>,
    pub private_bytes: Option<u64>,
    pub app_private_bytes: Option<u64>,
    pub ram_total: Option<u64>,
    pub gpu: Option<f64>,
    pub dedicated: Option<u64>,
    pub dedicated_total: Option<u64>,
    pub shared: Option<u64>,
}

impl Sample {
    pub fn script(&self) -> String {
        fn number<T: std::fmt::Display>(value: Option<T>) -> String {
            value.map_or_else(|| "null".to_owned(), |v| v.to_string())
        }
        format!(
            "window.setResources?.({{cpu:{},ram:{},ramPrivate:{},workingSet:{},privateBytes:{},appPrivateBytes:{},ramTotal:{},gpu:{},dedicated:{},dedicatedTotal:{},shared:{}}})",
            number(self.cpu),
            number(self.ram),
            self.ram_private,
            number(self.working_set),
            number(self.private_bytes),
            number(self.app_private_bytes),
            number(self.ram_total),
            number(self.gpu),
            number(self.dedicated),
            number(self.dedicated_total),
            number(self.shared)
        )
    }
}

pub fn start(proxy: EventLoopProxy<UserEvent>) -> SyncSender<(Vec<u32>, bool)> {
    let (sender, receiver) = mpsc::sync_channel::<(Vec<u32>, bool)>(1);
    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        let mut monitor = windows_monitor::Monitor::new();
        while let Ok((ids, detailed)) = receiver.recv() {
            #[cfg(target_os = "windows")]
            let sample = monitor.sample(&ids, detailed);
            #[cfg(not(target_os = "windows"))]
            let sample = {
                let _ = (ids, detailed);
                Sample::default()
            };
            if proxy.send_event(UserEvent::ResourceUpdate(sample)).is_err() {
                break;
            }
        }
    });
    sender
}

#[cfg(target_os = "windows")]
mod windows_monitor {
    use super::Sample;
    use std::{
        collections::{HashMap, HashSet},
        time::Instant,
    };
    use windows::{
        Win32::{
            Foundation::{CloseHandle, FILETIME},
            Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1},
            System::{
                Performance::*,
                ProcessStatus::{
                    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
                    PROCESS_MEMORY_COUNTERS_EX2,
                },
                SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
                Threading::{
                    GetProcessTimes, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
                },
            },
        },
        core::{PCWSTR, w},
    };

    struct GpuCounters {
        query: isize,
        engine: Option<isize>,
        dedicated: Option<isize>,
        shared: Option<isize>,
    }

    impl GpuCounters {
        fn new() -> Option<Self> {
            let mut query = 0;
            if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
                return None;
            }
            let add = |path: PCWSTR| {
                let mut counter = 0;
                (unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) } == 0)
                    .then_some(counter)
            };
            Some(Self {
                query,
                engine: add(w!(r"\GPU Engine(*)\Utilization Percentage")),
                dedicated: add(w!(r"\GPU Process Memory(*)\Dedicated Usage")),
                shared: add(w!(r"\GPU Process Memory(*)\Shared Usage")),
            })
        }

        fn values(counter: Option<isize>) -> Option<Vec<(String, f64)>> {
            let counter = counter?;
            let (mut size, mut count) = (0, 0);
            let status = unsafe {
                PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None)
            };
            if status != PDH_MORE_DATA || size == 0 {
                return None;
            }
            // The PDH buffer contains aligned structures and their strings.
            let mut buffer = vec![0usize; (size as usize).div_ceil(std::mem::size_of::<usize>())];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let status = unsafe {
                PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut size,
                    &mut count,
                    Some(items),
                )
            };
            if status != 0 {
                return None;
            }
            let mut values = Vec::new();
            for item in unsafe { std::slice::from_raw_parts(items, count as usize) } {
                if item.FmtValue.CStatus <= 1 {
                    if let Ok(name) = unsafe { item.szName.to_string() } {
                        let value = unsafe { item.FmtValue.Anonymous.doubleValue };
                        if value.is_finite() && value >= 0.0 {
                            values.push((name, value));
                        }
                    }
                }
            }
            (!values.is_empty()).then_some(values)
        }
    }

    impl Drop for GpuCounters {
        fn drop(&mut self) {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }

    fn instance(name: &str) -> Option<(u32, &str)> {
        let rest = name.strip_prefix("pid_")?;
        let (pid, engine) = rest.split_once('_')?;
        Some((pid.parse().ok()?, engine))
    }

    fn ticks(time: FILETIME) -> u64 {
        ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
    }

    fn memory_total() -> Option<u64> {
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
        Some(status.ullTotalPhys)
    }

    fn vram_total() -> Option<u64> {
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
        let mut total = 0u64;
        for index in 0..64 {
            let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
                break;
            };
            let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0 {
                total = total.saturating_add(desc.DedicatedVideoMemory as u64);
            }
        }
        (total > 0).then_some(total)
    }

    pub struct Monitor {
        gpu: Option<GpuCounters>,
        gpu_attempted: bool,
        previous: HashMap<u32, u64>,
        last: Option<Instant>,
        ram_total: Option<u64>,
        dedicated_total: Option<u64>,
        cores: usize,
    }

    impl Monitor {
        pub fn new() -> Self {
            Self {
                gpu: None,
                gpu_attempted: false,
                previous: HashMap::new(),
                last: None,
                ram_total: memory_total(),
                dedicated_total: None,
                cores: std::thread::available_parallelism().map_or(1, usize::from),
            }
        }

        pub fn sample(&mut self, ids: &[u32], detailed: bool) -> Sample {
            if detailed && !self.gpu_attempted {
                self.gpu = GpuCounters::new();
                self.gpu_attempted = true;
                self.dedicated_total = vram_total();
            } else if !detailed {
                self.gpu = None;
                self.gpu_attempted = false;
                self.previous.clear();
                self.last = None;
            }
            let now = Instant::now();
            let elapsed = self.last.map(|last| now.duration_since(last).as_secs_f64());
            let mut current = HashMap::new();
            let mut ram = 0u64;
            let mut working_sets = 0u64;
            let mut private_bytes = 0u64;
            let mut app_private_bytes = None;
            let mut measured = 0;
            let mut ram_private = true;
            let mut delta = 0u64;
            for &id in ids {
                let Ok(handle) = (unsafe {
                    OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, id)
                }) else {
                    continue;
                };
                let (mut creation, mut exit, mut kernel, mut user) = (
                    FILETIME::default(),
                    FILETIME::default(),
                    FILETIME::default(),
                    FILETIME::default(),
                );
                if detailed
                    && unsafe {
                        GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
                    }
                    .is_ok()
                {
                    let total = ticks(kernel).saturating_add(ticks(user));
                    if let Some(old) = self.previous.get(&id) {
                        delta = delta.saturating_add(total.saturating_sub(*old));
                    }
                    current.insert(id, total);
                }
                let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
                    cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
                    ..Default::default()
                };
                if unsafe {
                    GetProcessMemoryInfo(
                        handle,
                        (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2)
                            .cast::<PROCESS_MEMORY_COUNTERS>(),
                        counters.cb,
                    )
                }
                .is_ok()
                {
                    ram = ram.saturating_add(counters.PrivateWorkingSetSize as u64);
                    working_sets = working_sets.saturating_add(counters.WorkingSetSize as u64);
                    private_bytes = private_bytes.saturating_add(counters.PrivateUsage as u64);
                    if id == std::process::id() {
                        app_private_bytes = Some(counters.PrivateUsage as u64);
                    }
                    measured += 1;
                } else {
                    let mut fallback = PROCESS_MEMORY_COUNTERS_EX {
                        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                        ..Default::default()
                    };
                    if unsafe {
                        GetProcessMemoryInfo(
                            handle,
                            (&mut fallback as *mut PROCESS_MEMORY_COUNTERS_EX)
                                .cast::<PROCESS_MEMORY_COUNTERS>(),
                            fallback.cb,
                        )
                    }
                    .is_ok()
                    {
                        ram = ram.saturating_add(fallback.WorkingSetSize as u64);
                        working_sets = working_sets.saturating_add(fallback.WorkingSetSize as u64);
                        private_bytes = private_bytes.saturating_add(fallback.PrivateUsage as u64);
                        if id == std::process::id() {
                            app_private_bytes = Some(fallback.PrivateUsage as u64);
                        }
                        ram_private = false;
                        measured += 1;
                    }
                }
                let _ = unsafe { CloseHandle(handle) };
            }
            let cpu = elapsed.filter(|seconds| *seconds > 0.0).map(|seconds| {
                (delta as f64 / 10_000_000.0 / seconds / self.cores as f64 * 100.0)
                    .clamp(0.0, 100.0)
            });
            self.previous = current;
            self.last = detailed.then_some(now);
            let set: HashSet<u32> = if detailed {
                ids.iter().copied().collect()
            } else {
                HashSet::new()
            };
            let (mut gpu, mut dedicated, mut shared) = (None, None, None);
            if let Some(counters) = &self.gpu {
                if unsafe { PdhCollectQueryData(counters.query) } == 0 {
                    if let Some(values) = GpuCounters::values(counters.engine) {
                        let mut engines: HashMap<String, f64> = HashMap::new();
                        for (name, value) in values {
                            if let Some((pid, engine)) = instance(&name)
                                && set.contains(&pid)
                            {
                                *engines.entry(engine.to_owned()).or_default() += value;
                            }
                        }
                        gpu = Some(engines.values().copied().fold(0.0, f64::max).min(100.0));
                    }
                    let sum = |counter| {
                        GpuCounters::values(counter).map(|values| {
                            values
                                .into_iter()
                                .filter(|(name, _)| {
                                    instance(name).is_some_and(|(pid, _)| set.contains(&pid))
                                })
                                .map(|(_, value)| value as u64)
                                .sum::<u64>()
                        })
                    };
                    dedicated = sum(counters.dedicated);
                    shared = sum(counters.shared);
                }
            }
            Sample {
                cpu,
                ram: (measured > 0).then_some(if ram_private { ram } else { working_sets }),
                ram_private,
                working_set: (measured > 0).then_some(working_sets),
                private_bytes: (measured > 0).then_some(private_bytes),
                app_private_bytes,
                ram_total: self.ram_total,
                gpu,
                dedicated,
                dedicated_total: self.dedicated_total,
                shared,
            }
        }
    }
}
