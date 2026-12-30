#![cfg(not(target_arch = "wasm32"))]

use darkroom_astro::{Astro, StackOptions, StackResult};
use image::{Rgba, Rgba32FImage};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    ptr,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

struct ControlledAllocator;

static MONITOR: Mutex<()> = Mutex::new(());
static FAIL_SIZE: AtomicUsize = AtomicUsize::new(0);
static FAIL_OCCURRENCE: AtomicUsize = AtomicUsize::new(0);
static MATCHES: AtomicUsize = AtomicUsize::new(0);
static TRIGGERED: AtomicBool = AtomicBool::new(false);

unsafe impl GlobalAlloc for ControlledAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if should_fail(layout.size()) {
            return ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if should_fail(layout.size()) {
            return ptr::null_mut();
        }
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if should_fail(new_size) {
            return ptr::null_mut();
        }
        unsafe { System.realloc(pointer, layout, new_size) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: ControlledAllocator = ControlledAllocator;

fn should_fail(size: usize) -> bool {
    let target: usize = FAIL_SIZE.load(Ordering::SeqCst);
    if target == 0 || size != target {
        return false;
    }
    let occurrence: usize = MATCHES.fetch_add(1, Ordering::SeqCst) + 1;
    if occurrence == FAIL_OCCURRENCE.load(Ordering::SeqCst) {
        TRIGGERED.store(true, Ordering::SeqCst);
        FAIL_SIZE.store(0, Ordering::SeqCst);
        return true;
    }
    false
}

fn assert_buffer_failure(
    image: &Rgba32FImage,
    gains: [f32; 6],
    noise: [f32; 6],
    allocation_size: usize,
    occurrence: usize,
) {
    let expected: &str = "亮度小波工作内存不足，请裁切或缩小图像后重试";
    MATCHES.store(0, Ordering::SeqCst);
    TRIGGERED.store(false, Ordering::SeqCst);
    FAIL_OCCURRENCE.store(occurrence, Ordering::SeqCst);
    FAIL_SIZE.store(allocation_size, Ordering::SeqCst);
    let result: Result<Rgba32FImage, String> = Astro::luma_wavelets(image, gains, noise, 0.0);
    FAIL_SIZE.store(0, Ordering::SeqCst);
    assert!(
        TRIGGERED.load(Ordering::SeqCst),
        "allocation size {allocation_size} occurrence {occurrence} was not reached"
    );
    assert_eq!(result.unwrap_err(), expected);
}

#[test]
fn mean_stack_does_not_allocate_a_sample_buffer_per_row() -> Result<(), String> {
    let _guard = MONITOR.lock().unwrap();
    let image: Rgba32FImage = Rgba32FImage::from_pixel(31, 257, Rgba([0.25, 0.5, 2.0, 1.0]));
    let frames: [&Rgba32FImage; 13] = [&image; 13];
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(1.0);
    let bytes: usize = frames.len() * size_of::<[f32; 4]>();
    assert_eq!(Astro::stack(&frames, &options)?.get_used(), frames.len());
    FAIL_OCCURRENCE.store(usize::MAX, Ordering::SeqCst);
    FAIL_SIZE.store(bytes, Ordering::SeqCst);
    MATCHES.store(0, Ordering::SeqCst);
    let result: Result<StackResult, String> = Astro::stack(&frames, &options);
    FAIL_SIZE.store(0, Ordering::SeqCst);
    let allocations: usize = MATCHES.load(Ordering::SeqCst);
    assert_eq!(result?.get_image(), &image);
    assert!(
        allocations < image.height() as usize,
        "{allocations} sample-sized allocations"
    );
    Ok(())
}

#[test]
fn stack_analysis_does_not_allocate_a_full_rgba_result() -> Result<(), String> {
    let _guard = MONITOR.lock().unwrap();
    let image: Rgba32FImage = Rgba32FImage::from_pixel(523, 271, Rgba([0.25, 0.5, 2.0, 1.0]));
    let frames: [&Rgba32FImage; 2] = [&image, &image];
    let options: StackOptions = StackOptions::default();
    let bytes: usize = 523 * 271 * size_of::<[f32; 4]>();
    let measure = |render: bool| -> Result<usize, String> {
        MATCHES.store(0, Ordering::SeqCst);
        FAIL_OCCURRENCE.store(usize::MAX, Ordering::SeqCst);
        FAIL_SIZE.store(bytes, Ordering::SeqCst);
        let used: Result<usize, String> = if render {
            Astro::stack(&frames, &options).map(|stack| stack.get_used())
        } else {
            Astro::analyze_stack(&frames, &options).map(|report| report.get_used())
        };
        FAIL_SIZE.store(0, Ordering::SeqCst);
        assert_eq!(used?, 2);
        Ok(MATCHES.load(Ordering::SeqCst))
    };
    assert!(measure(true)? >= 1, "full stack must exercise the monitor");
    assert_eq!(measure(false)?, 0, "report allocated a full RGBA buffer");
    Ok(())
}

#[test]
fn controlled_allocator_failures_return_buffer_error() {
    let _guard = MONITOR.lock().unwrap();
    let selected: String = std::env::var("LUMA_WAVELET_ALLOC_CASE").unwrap_or_default();
    let neutral: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([2.0, 1.0, 0.5, 1.0]));
    let pixel_bytes: usize = size_of::<f32>() * 4;
    if selected.is_empty() || selected == "neutral-output" {
        assert_buffer_failure(&neutral, [0.0; 6], [0.0; 6], pixel_bytes, 1);
    }
    if selected.is_empty() || selected != "neutral-output" {
        let gains: [f32; 6] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let noise: [f32; 6] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let warmup: Rgba32FImage = Astro::luma_wavelets(&neutral, gains, noise, 0.0).unwrap();
        drop(warmup);
        if selected.is_empty() || selected == "initial-state" {
            assert_buffer_failure(&neutral, gains, noise, size_of::<[f64; 3]>(), 1);
        }
        if selected.is_empty() || selected == "sample-indices" {
            assert_buffer_failure(&neutral, gains, noise, size_of::<usize>(), 1);
        }
        if selected.is_empty() || selected == "sample-values" {
            assert_buffer_failure(&neutral, gains, noise, size_of::<f64>(), 2);
        }
        if selected.is_empty() || selected == "horizontal-scratch" {
            assert_buffer_failure(&neutral, gains, noise, size_of::<[f64; 2]>(), 1);
        }
        if selected.is_empty() || selected == "filtered-output" {
            assert_buffer_failure(&neutral, gains, noise, pixel_bytes, 2);
        }
    }
}
