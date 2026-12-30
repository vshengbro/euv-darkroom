use super::*;

thread_local! {
    static TRACK_ALLOCATIONS: Cell<bool> = const { Cell::new(false) };
    static LIVE_BYTES: Cell<usize> = const { Cell::new(0) };
    static PEAK_LIVE_BYTES: Cell<usize> = const { Cell::new(0) };
    static ALLOCATED_BYTES: Cell<usize> = const { Cell::new(0) };
    static ALLOCATION_COUNT: Cell<usize> = const { Cell::new(0) };
}

struct RawAllocationTracker;

fn tracking_enabled() -> bool {
    TRACK_ALLOCATIONS
        .try_with(|tracked: &Cell<bool>| tracked.get())
        .unwrap_or(false)
}

fn record_allocation(size: usize) {
    if !tracking_enabled() {
        return;
    }
    LIVE_BYTES.with(|live: &Cell<usize>| {
        let current: usize = live.get() + size;
        live.set(current);
        PEAK_LIVE_BYTES.with(|peak: &Cell<usize>| peak.set(peak.get().max(current)));
    });
    ALLOCATED_BYTES.with(|allocated: &Cell<usize>| allocated.set(allocated.get() + size));
    ALLOCATION_COUNT.with(|count: &Cell<usize>| count.set(count.get() + 1));
}

fn record_deallocation(size: usize) {
    if !tracking_enabled() {
        return;
    }
    LIVE_BYTES.with(|live: &Cell<usize>| live.set(live.get() - size));
}

unsafe impl GlobalAlloc for RawAllocationTracker {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer: *mut u8 = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            record_allocation(layout.size());
        }
        pointer
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer: *mut u8 = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            record_allocation(layout.size());
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        record_deallocation(layout.size());
        unsafe { System.dealloc(pointer, layout) };
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer: *mut u8 = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() && tracking_enabled() {
            LIVE_BYTES.with(|live: &Cell<usize>| {
                live.set(live.get() - layout.size() + new_size);
                let current: usize = live.get();
                PEAK_LIVE_BYTES.with(|peak: &Cell<usize>| peak.set(peak.get().max(current)));
            });
            ALLOCATED_BYTES
                .with(|allocated: &Cell<usize>| allocated.set(allocated.get() + new_size));
            ALLOCATION_COUNT.with(|count: &Cell<usize>| count.set(count.get() + 1));
        }
        new_pointer
    }
}

#[global_allocator]
static RAW_ALLOCATOR: RawAllocationTracker = RawAllocationTracker;

fn byte_entry(tag: u16, values: &[u8]) -> (u16, u16, u32, Vec<u8>) {
    (tag, 1, values.len() as u32, values.to_vec())
}

fn short_entry(tag: u16, values: &[u16]) -> (u16, u16, u32, Vec<u8>) {
    let data: Vec<u8> = values
        .iter()
        .flat_map(|value: &u16| value.to_le_bytes())
        .collect();
    (tag, 3, values.len() as u32, data)
}

fn long_entry(tag: u16, values: &[u32]) -> (u16, u16, u32, Vec<u8>) {
    let data: Vec<u8> = values
        .iter()
        .flat_map(|value: &u32| value.to_le_bytes())
        .collect();
    (tag, 4, values.len() as u32, data)
}

fn ascii_entry(tag: u16, value: &str) -> (u16, u16, u32, Vec<u8>) {
    let mut data: Vec<u8> = value.as_bytes().to_vec();
    data.push(0);
    (tag, 2, data.len() as u32, data)
}

fn rational_entry(tag: u16, values: &[(u32, u32)]) -> (u16, u16, u32, Vec<u8>) {
    let data: Vec<u8> = values
        .iter()
        .flat_map(|(numerator, denominator)| {
            numerator
                .to_le_bytes()
                .into_iter()
                .chain(denominator.to_le_bytes())
        })
        .collect();
    (tag, 5, values.len() as u32, data)
}

fn generated_sample(x: u32, y: u32) -> u16 {
    (x * 7_919 + y * 104_729 + (x * y) * 17) as u16
}

fn generated_dng(width: u16, height: u16, orientation: u16) -> Vec<u8> {
    generated_dng_photometric(width, height, orientation, 32803)
}

fn generated_dng_photometric(
    width: u16,
    height: u16,
    orientation: u16,
    photometric: u16,
) -> Vec<u8> {
    let sample_count: usize = width as usize * height as usize;
    let mut entries: Vec<(u16, u16, u32, Vec<u8>)> = vec![
        short_entry(256, &[width]),
        short_entry(257, &[height]),
        short_entry(258, &[16]),
        short_entry(259, &[1]),
        short_entry(262, &[photometric]),
        long_entry(273, &[0]),
        short_entry(274, &[orientation]),
        short_entry(277, &[1]),
        long_entry(278, &[height as u32]),
        long_entry(279, &[(sample_count * 2) as u32]),
        short_entry(284, &[1]),
        ascii_entry(271, "Darkroom"),
        ascii_entry(272, "Generated CFA"),
        byte_entry(50706, &[1, 4, 0, 0]),
        byte_entry(50707, &[1, 1, 0, 0]),
        ascii_entry(50708, "Darkroom generated RAW"),
        short_entry(50714, &[0]),
        long_entry(50717, &[65_535]),
        rational_entry(50728, &[(1, 1), (1, 1), (1, 1)]),
        rational_entry(
            50721,
            &[
                (1, 1),
                (0, 1),
                (0, 1),
                (0, 1),
                (1, 1),
                (0, 1),
                (0, 1),
                (0, 1),
                (1, 1),
            ],
        ),
        short_entry(50778, &[21]),
    ];
    if photometric == 32803 {
        entries.extend([
            short_entry(33421, &[2, 2]),
            byte_entry(33422, &[0, 1, 1, 2]),
            byte_entry(50710, &[0, 1, 2]),
            short_entry(50711, &[1]),
        ]);
    }
    entries.sort_by_key(|(tag, _, _, _)| *tag);
    let ifd_length: usize = 2 + entries.len() * 12 + 4;
    let external_length: usize = entries
        .iter()
        .filter(|(_, field_type, count, _)| {
            let size: usize = match field_type {
                1 | 2 => 1,
                3 => 2,
                4 => 4,
                5 => 8,
                _ => 0,
            };
            size * *count as usize > 4
        })
        .map(|(_, field_type, count, data)| {
            let size: usize = match field_type {
                1 | 2 => 1,
                3 => 2,
                4 => 4,
                5 => 8,
                _ => 0,
            };
            debug_assert_eq!(size * *count as usize, data.len());
            data.len()
        })
        .sum();
    let raw_offset: u32 = (8 + ifd_length + external_length) as u32;
    for entry in &mut entries {
        if entry.0 == 273 {
            entry.3 = raw_offset.to_le_bytes().to_vec();
        }
    }
    let mut bytes: Vec<u8> = Vec::with_capacity(raw_offset as usize + sample_count * 2);
    bytes.extend_from_slice(b"II");
    bytes.extend_from_slice(&42_u16.to_le_bytes());
    bytes.extend_from_slice(&8_u32.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut external: Vec<u8> = Vec::with_capacity(external_length);
    for (tag, field_type, count, data) in entries {
        bytes.extend_from_slice(&tag.to_le_bytes());
        bytes.extend_from_slice(&field_type.to_le_bytes());
        bytes.extend_from_slice(&count.to_le_bytes());
        let size: usize = match field_type {
            1 | 2 => 1,
            3 => 2,
            4 => 4,
            5 => 8,
            _ => 0,
        };
        if size * count as usize <= 4 {
            bytes.extend_from_slice(&data);
            bytes.resize(bytes.len() + 4 - data.len(), 0);
        } else {
            let offset: u32 = (8 + ifd_length + external.len()) as u32;
            bytes.extend_from_slice(&offset.to_le_bytes());
            external.extend_from_slice(&data);
        }
    }
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.append(&mut external);
    debug_assert_eq!(bytes.len(), raw_offset as usize);
    for y in 0..height {
        for x in 0..width {
            let value: u16 = generated_sample(x as u32, y as u32);
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    bytes
}

fn expected_source_coordinates(
    width: u32,
    height: u32,
    orientation: u16,
    x: u32,
    y: u32,
) -> (u32, u32) {
    match orientation {
        1 => (x, y),
        2 => (width - 1 - x, y),
        3 => (width - 1 - x, height - 1 - y),
        4 => (x, height - 1 - y),
        5 => (y, x),
        6 => (y, height - 1 - x),
        7 => (width - 1 - y, height - 1 - x),
        8 => (width - 1 - y, x),
        _ => panic!("unsupported test orientation"),
    }
}

fn expected_oriented_pixel(image: &Rgba32FImage, orientation: u16, x: u32, y: u32) -> [f32; 4] {
    let (source_x, source_y): (u32, u32) =
        expected_source_coordinates(image.width(), image.height(), orientation, x, y);
    image.get_pixel(source_x, source_y).0
}

#[test]
fn raw_decoder_rejects_malformed_input_without_panicking() {
    let result: Result<Vec<Rgba32FImage>, String> = Formats::decode(b"not a raw file", "dng");
    assert!(result.is_err());
}

#[test]
fn raw_decoder_develops_generated_cfa_dng() {
    let frames: Vec<Rgba32FImage> = Formats::decode(&generated_dng(12, 8, 1), "dng").unwrap();
    assert_eq!(frames.len(), 1);
    let image: &Rgba32FImage = &frames[0];
    assert_eq!((image.width(), image.height()), (12, 8));
    assert!(
        image
            .as_raw()
            .iter()
            .any(|value: &f32| *value != image.as_raw()[0])
    );
    assert!(
        image
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel: &[f32; 4]| pixel[3] == 1.0)
    );
}

#[test]
fn raw_decoder_preserves_generated_cfa_values_for_every_orientation() {
    let normal: Vec<Rgba32FImage> = Formats::decode(&generated_dng(12, 8, 1), "dng").unwrap();
    let reference: &Rgba32FImage = &normal[0];
    for orientation in 1..=8 {
        let frames: Vec<Rgba32FImage> =
            Formats::decode(&generated_dng(12, 8, orientation), "dng").unwrap();
        assert_eq!(frames.len(), 1);
        let image: &Rgba32FImage = &frames[0];
        let expected: (u32, u32) = if orientation <= 4 { (12, 8) } else { (8, 12) };
        assert_eq!((image.width(), image.height()), expected);
        for y in 0..image.height() {
            for x in 0..image.width() {
                assert_eq!(
                    image.get_pixel(x, y).0,
                    expected_oriented_pixel(reference, orientation, x, y),
                    "orientation {orientation} at ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn raw_decoder_preserves_linear_source_samples_for_every_orientation() {
    let width: u16 = 7;
    let height: u16 = 5;
    for orientation in 1..=8 {
        let frames: Vec<Rgba32FImage> = Formats::decode(
            &generated_dng_photometric(width, height, orientation, 34892),
            "dng",
        )
        .unwrap();
        assert_eq!(frames.len(), 1);
        let image: &Rgba32FImage = &frames[0];
        let expected: (u32, u32) = if orientation <= 4 {
            (width as u32, height as u32)
        } else {
            (height as u32, width as u32)
        };
        assert_eq!((image.width(), image.height()), expected);
        for y in 0..image.height() {
            for x in 0..image.width() {
                let (source_x, source_y): (u32, u32) =
                    expected_source_coordinates(width as u32, height as u32, orientation, x, y);
                let value: f32 = f32::from(generated_sample(source_x, source_y)) / 65_535.0;
                assert_eq!(
                    image.get_pixel(x, y).0,
                    [value, value, value, 1.0],
                    "orientation {orientation} at ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn raw_decoder_transposed_development_stays_within_single_output_memory_budget() {
    let width: u16 = 1_536;
    let height: u16 = 1_024;
    let pixels: usize = width as usize * height as usize;
    drop(Formats::decode(&generated_dng(12, 8, 1), "dng").unwrap());
    let encoded: Vec<u8> = generated_dng(width, height, 5);
    LIVE_BYTES.with(|live: &Cell<usize>| live.set(0));
    PEAK_LIVE_BYTES.with(|peak: &Cell<usize>| peak.set(0));
    ALLOCATED_BYTES.with(|allocated: &Cell<usize>| allocated.set(0));
    ALLOCATION_COUNT.with(|count: &Cell<usize>| count.set(0));
    TRACK_ALLOCATIONS.with(|tracked: &Cell<bool>| tracked.set(true));
    let result: Result<Vec<Rgba32FImage>, String> = Formats::decode(&encoded, "dng");
    TRACK_ALLOCATIONS.with(|tracked: &Cell<bool>| tracked.set(false));
    let frames: Vec<Rgba32FImage> = result.unwrap();
    assert_eq!(
        (frames[0].width(), frames[0].height()),
        (height as u32, width as u32)
    );
    let allocated_bytes: usize = ALLOCATED_BYTES.with(|allocated: &Cell<usize>| allocated.get());
    let peak_live_bytes: usize = PEAK_LIVE_BYTES.with(|peak: &Cell<usize>| peak.get());
    let allocation_count: usize = ALLOCATION_COUNT.with(|count: &Cell<usize>| count.get());
    println!(
        "peak_live_bytes={peak_live_bytes} allocated_bytes={allocated_bytes} allocations={allocation_count}"
    );
    let peak_budget: usize = pixels * 32 + 1_048_576;
    let allocation_budget: usize = pixels * 64;
    assert!(
        peak_live_bytes <= peak_budget,
        "orientation allocated an extra RGBA32F frame: {peak_live_bytes} bytes for {pixels} pixels"
    );
    assert!(
        allocated_bytes <= allocation_budget,
        "cumulative allocations exceeded the RAW development budget: {allocated_bytes} bytes for {pixels} pixels"
    );
}
