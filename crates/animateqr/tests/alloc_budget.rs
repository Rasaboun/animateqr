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

/// Runs `f` on a 4-thread pool when built with `parallel`. Frames are drawn
/// in batches of one per thread and resize rows split per thread, so memory
/// per frame grows with the thread count; a fixed pool makes the budgets
/// hold on any machine.
fn on_4_threads<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    #[cfg(feature = "parallel")]
    return rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap()
        .install(f);
    #[cfg(not(feature = "parallel"))]
    f()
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
    let (_image, usage) =
        on_4_threads(|| measure(|| renderer.render_art(&code, &style, &picture, &art).unwrap()));
    eprintln!("art 1200: {usage:?}");
    assert!(usage.peak <= 2 * 1024 * 1024, "{usage:?}");
}

/// A `frames`-frame opaque `w` x `h` GIF, built before any measurement.
fn opaque_gif(w: u16, h: u16, frames: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut e = gif::Encoder::new(&mut out, w, h, &[]).unwrap();
    for k in 0..frames {
        let mut px = opaque_picture(w as u32, h as u32, k)
            .as_image()
            .pixels()
            .to_vec();
        let mut f = gif::Frame::from_rgba_speed(w, h, &mut px, 30);
        f.delay = 4;
        e.write_frame(&f).unwrap();
    }
    drop(e);
    out
}

// Pushed 720p video frames are drawn without full-size copies: under 1.76 MB allocated per frame (it was about 8.8 MB), threads or not.
#[test]
fn pushed_720p_frames_allocate_under_1_76_mb_each() {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let code = code();
    let frames: Vec<Picture> = (0..4).map(|k| opaque_picture(1280, 720, k)).collect();
    let (style, art) = (Style::default(), ArtOptions::default());
    let ((), usage) = on_4_threads(|| {
        let mut writer = Renderer::cpu()
            .gif_writer(&code, &style, &art, Vec::new(), &GifOptions::default())
            .unwrap();
        for f in &frames[..2] {
            writer.push_frame(f, 40).unwrap();
        }
        measure(|| {
            for i in 0..20 {
                writer.push_frame(&frames[i % 4], 40).unwrap();
            }
        })
    });
    eprintln!(
        "720p push, per frame: {} bytes ({usage:?})",
        usage.total / 20
    );
    assert!(usage.total / 20 <= 1_850_000, "{usage:?}");
}

// A GIF's frames are read and drawn without per-frame copies: under 1 MB allocated per 480 x 480 frame (it was about 5.1 MB), threads or not.
#[test]
fn gif_input_frames_allocate_under_1_mb_each() {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (code, gif) = (code(), opaque_gif(480, 480, 30));
    let (style, art) = (Style::default(), ArtOptions::default());
    let (_out, usage) = on_4_threads(|| {
        measure(|| {
            gif_from_gif(
                &Renderer::cpu(),
                &code,
                &style,
                &art,
                &gif,
                &GifOptions::default(),
            )
            .unwrap()
        })
    });
    eprintln!(
        "gif input, per frame: {} bytes ({usage:?})",
        usage.total / 30
    );
    assert!(usage.total / 30 <= 1_050_000, "{usage:?}");
}

// Large frames are drawn only as many at a time as fit in the writer's 64 MiB budget: a 1696 px animation (about 23 MB per frame in flight) peaks under 64 MiB on 4 threads (it was about 97 MB, one frame per thread).
#[test]
fn large_frames_on_4_threads_peak_under_64_mib() {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut options = EncodeOptions::default();
    options.version = Some(7);
    let code = Code::encode("https://example.com/animateqr", &options).unwrap();
    let mut style = Style::default();
    style.module_px = 32;
    // mono skips the colour quantizer, which is slow on 2.9 MP frames in debug builds
    let mut art = ArtOptions::default();
    art.color = ColorMode::Mono;
    assert_eq!((code.size() + 8) * 32, 1696); // 4-module quiet zone each side
    let frames: Vec<Picture> = (0..4).map(|k| opaque_picture(1280, 720, k)).collect();
    let (_out, usage) = on_4_threads(|| {
        measure(|| {
            let mut writer = Renderer::cpu()
                .gif_writer(&code, &style, &art, std::io::sink(), &GifOptions::default())
                .unwrap();
            for f in &frames {
                writer.push_frame(f, 40).unwrap();
            }
            writer.finish().unwrap()
        })
    });
    eprintln!("1696 px frames: {usage:?}");
    assert!(usage.peak <= 64 << 20, "{usage:?}");
}
