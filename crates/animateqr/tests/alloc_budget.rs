//! Memory budgets, measured with a counting allocator, so the savings of
//! performance step A (no full-size picture copies, buffers reused between
//! frames) cannot silently come back.
use animateqr::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

struct Counting;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static TOTAL: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = CURRENT.fetch_add(layout.size(), SeqCst) + layout.size();
        PEAK.fetch_max(now, SeqCst);
        TOTAL.fetch_add(layout.size(), SeqCst);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), SeqCst);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Every test holds this, so two measurements never overlap.
static LOCK: Mutex<()> = Mutex::new(());

/// Bytes allocated while a closure ran: `peak` above what was live when it
/// started, and `total` allocated (freed or not).
#[derive(Debug)]
struct Usage {
    peak: usize,
    total: usize,
}

fn measure<T>(f: impl FnOnce() -> T) -> (T, Usage) {
    let base = CURRENT.load(SeqCst);
    PEAK.store(base, SeqCst);
    TOTAL.store(0, SeqCst);
    let out = f();
    let usage = Usage {
        peak: PEAK.load(SeqCst) - base,
        total: TOTAL.load(SeqCst),
    };
    (out, usage)
}

/// A `w` x `h` opaque picture of pseudo-random colours; `k` varies it.
fn opaque_picture(w: u32, h: u32, k: u32) -> Picture {
    let mut s = 12_345u32 ^ k.wrapping_mul(2_654_435_761);
    let px = (0..w * h)
        .flat_map(|i| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            [
                ((i % w + k * 4) % 256) as u8,
                (i / w % 256) as u8,
                (s >> 24) as u8,
                255,
            ]
        })
        .collect();
    Picture::from_rgba(w, h, px, &Limits::default()).unwrap()
}

fn code() -> Code {
    Code::encode("https://example.com/animateqr", &EncodeOptions::default()).unwrap()
}

// An art code from a 1200 x 1200 photo never holds a full-size copy of it: the peak stays under 2 MB.
#[test]
fn art_from_a_large_opaque_picture_peaks_below_2_mb() {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (code, picture) = (code(), opaque_picture(1200, 1200, 0));
    let (style, art, renderer) = (Style::default(), ArtOptions::default(), Renderer::cpu());
    let (_image, usage) = measure(|| renderer.render_art(&code, &style, &picture, &art).unwrap());
    eprintln!("art 1200: {usage:?}");
    assert!(usage.peak <= 2 * 1024 * 1024, "{usage:?}");
}
