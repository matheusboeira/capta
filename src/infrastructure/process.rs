use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            Memory::{HeapOptimizeResources, HeapSetInformation},
            Threading::{CreateMutexW, Sleep},
        },
        UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
    },
    core::{PCWSTR, Result, w},
};

const SINGLE_INSTANCE_NAME: PCWSTR = w!("Local\\capta.single-instance");
const CLAIM_RETRY_MS: u32 = 100;
const HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION: u32 = 1;

#[repr(C)]
struct HeapOptimizeResourcesInformation {
    version: u32,
    flags: u32,
}

pub struct SingleInstance {
    mutex: HANDLE,
}

impl SingleInstance {
    pub fn claim() -> Result<Option<SingleInstance>> {
        let mutex = unsafe { CreateMutexW(None, false, SINGLE_INSTANCE_NAME)? };
        let is_taken = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;

        if is_taken {
            let _ = unsafe { CloseHandle(mutex) };
            return Ok(None);
        }

        Ok(Some(SingleInstance { mutex }))
    }

    pub fn claim_within(tries: u32) -> Result<Option<SingleInstance>> {
        for _ in 0..tries {
            if let Some(instance) = SingleInstance::claim()? {
                return Ok(Some(instance));
            }

            unsafe { Sleep(CLAIM_RETRY_MS) };
        }

        Ok(None)
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.mutex) };
    }
}

pub fn use_physical_pixels_and_com() -> Result<()> {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };

    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }
}

pub fn release_free_heap_memory() {
    let request = HeapOptimizeResourcesInformation { version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, flags: 0 };
    let size = size_of::<HeapOptimizeResourcesInformation>();

    let _ = unsafe { HeapSetInformation(None, HeapOptimizeResources, Some((&raw const request).cast()), size) };
}

#[cfg(test)]
mod tests {
    use std::thread;

    use windows::Win32::System::Memory::{
        HEAP_NONE, HeapAlloc, HeapCreate, HeapDestroy, HeapFree, HeapWalk, MEM_COMMIT, MEMORY_BASIC_INFORMATION,
        PROCESS_HEAP_ENTRY, VirtualQuery,
    };

    use super::*;

    const THREADS: usize = 8;
    const BLOCKS_PER_THREAD: usize = 5_000;
    const LARGEST_BLOCK: usize = 4_000;
    const SMALLEST_BLOCK: usize = 16;
    const SIZE_STEP: usize = 7_919;
    const HEAP_REGION: u16 = 1;
    const LEFT_AT_MOST_ONE_IN: usize = 4;

    fn churn(heap: HANDLE, thread: usize) {
        let size_of_block = |index: usize| SMALLEST_BLOCK + (index * SIZE_STEP + thread) % LARGEST_BLOCK;
        let blocks: Vec<_> =
            (0..BLOCKS_PER_THREAD).map(|index| unsafe { HeapAlloc(heap, HEAP_NONE, size_of_block(index)) }).collect();

        for block in blocks {
            let _ = unsafe { HeapFree(heap, HEAP_NONE, Some(block)) };
        }
    }

    fn segment_bases(heap: HANDLE) -> Vec<usize> {
        let mut entry = PROCESS_HEAP_ENTRY::default();
        let entries = std::iter::from_fn(|| unsafe { HeapWalk(heap, &mut entry) }.is_ok().then_some(entry));
        let first_blocks = entries
            .filter(|entry| entry.wFlags == HEAP_REGION)
            .map(|entry| unsafe { entry.Anonymous.Region.lpFirstBlock });

        first_blocks.map(|block| region_of(block as usize).AllocationBase as usize).collect()
    }

    fn region_of(address: usize) -> MEMORY_BASIC_INFORMATION {
        let mut region = MEMORY_BASIC_INFORMATION::default();
        unsafe { VirtualQuery(Some(address as *const _), &mut region, size_of::<MEMORY_BASIC_INFORMATION>()) };

        region
    }

    fn committed_from(base: usize) -> usize {
        let regions = std::iter::successors(Some(region_of(base)), |region| {
            Some(region_of(region.BaseAddress as usize + region.RegionSize))
        });

        let in_allocation = regions.take_while(|region| region.AllocationBase as usize == base);

        in_allocation.filter(|region| region.State == MEM_COMMIT).map(|region| region.RegionSize).sum()
    }

    fn committed(heap: HANDLE) -> usize {
        segment_bases(heap).into_iter().map(committed_from).sum()
    }

    #[test]
    fn released_heap_memory_goes_back_to_windows() {
        let heap = unsafe { HeapCreate(HEAP_NONE, 0, 0) }.unwrap();
        let address = heap.0 as usize;

        thread::scope(|scope| {
            for thread in 0..THREADS {
                scope.spawn(move || churn(HANDLE(address as *mut _), thread));
            }
        });

        let kept = committed(heap);
        release_free_heap_memory();
        let left = committed(heap);
        let _ = unsafe { HeapDestroy(heap) };

        assert!(left * LEFT_AT_MOST_ONE_IN <= kept, "{left} of {kept} bytes stayed committed");
    }
}
