//! Which title functions drive the expensive paths: `VICTORY_CALLER_LOG=1`
//! counts the calls the layer notes, by kind and by the title address they
//! return to, and logs the busiest of each kind every five seconds. Off
//! unless asked for: nothing is captured or kept then.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// The entries logged per kind.
const TOP: usize = 20;

/// Whether caller logging is asked for (`VICTORY_CALLER_LOG=1`).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_CALLER_LOG").is_some_and(|v| v == "1"))
}

/// The address the title image was mapped at.
static IMAGE_BASE: OnceLock<usize> = OnceLock::new();
/// The image's size in memory, if its headers could be read.
static IMAGE_SIZE: OnceLock<usize> = OnceLock::new();

/// The calls counted so far: per kind and title caller.
static COUNTS: OnceLock<Mutex<HashMap<(&'static str, usize), u64>>> = OnceLock::new();

fn counts() -> &'static Mutex<HashMap<(&'static str, usize), u64>> {
    COUNTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Tells the log where the title image is: `base` is the address the image
/// was mapped at. Its size is read from the image's own headers.
pub fn set_image_base(base: usize) {
    let _ = IMAGE_BASE.set(base);
    let _ = IMAGE_SIZE.set(size_of_image(base));
}

/// The title image's `SizeOfImage`, read from the mapped PE32+ headers (0
/// if they cannot be read).
fn size_of_image(base: usize) -> usize {
    if base == 0 {
        return 0;
    }
    // SAFETY: `base` is the start of the mapped title image (the loader's),
    // so its DOS and NT headers are there and readable.
    unsafe {
        let e_lfanew = ((base + 0x3c) as *const u32).read_unaligned() as usize;
        if e_lfanew == 0 || e_lfanew > 0x1000 {
            return 0;
        }
        let nt = base + e_lfanew;
        if (nt as *const u32).read_unaligned() != u32::from_le_bytes(*b"PE\0\0") {
            return 0;
        }
        let optional = nt + 4 + 20;
        if (optional as *const u16).read_unaligned() != 0x20b {
            return 0;
        }
        ((optional + 0x38) as *const u32).read_unaligned() as usize
    }
}

/// Counts one call of `kind` whose caller is `caller`, a return address in
/// the title image (0 when it could not be captured). Does nothing when
/// logging is off.
pub fn note(kind: &'static str, caller: usize) {
    if caller == 0 || !on() {
        return;
    }
    let mut counts = counts().lock().unwrap_or_else(|e| e.into_inner());
    *counts.entry((kind, caller)).or_default() += 1;
}

/// The nearest return address inside the title image, up the stack (0 if
/// there is none, or if the image is not known yet).
#[cfg(windows)]
pub fn caller() -> usize {
    let Some(&base) = IMAGE_BASE.get() else {
        return 0;
    };
    let size = IMAGE_SIZE.get().copied().unwrap_or(0);
    let end = if size == 0 {
        usize::MAX
    } else {
        base.saturating_add(size)
    };
    let mut frames = [std::ptr::null_mut(); 24];
    // SAFETY: fills at most `frames.len()` return addresses into the array.
    let n = unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace(
            0,
            frames.len() as u32,
            frames.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    };
    for &frame in &frames[..usize::from(n)] {
        let address = frame as usize;
        if address >= base && address < end {
            return address;
        }
    }
    0
}

/// The nearest return address inside the title image, up the stack (0 on
/// hosts without one).
#[cfg(not(windows))]
pub fn caller() -> usize {
    0
}

/// Logs the busiest callers of each kind (the top [`TOP`]), by count, with
/// their offset into the title image (or raw address if outside it).
pub fn report() {
    if !on() {
        return;
    }
    let mut by_kind: HashMap<&'static str, Vec<(usize, u64)>> = HashMap::new();
    {
        let counts = counts().lock().unwrap_or_else(|e| e.into_inner());
        for (&(kind, caller), &count) in counts.iter() {
            by_kind.entry(kind).or_default().push((caller, count));
        }
    }
    let mut kinds: Vec<&'static str> = by_kind.keys().copied().collect();
    kinds.sort_unstable();
    for kind in kinds {
        let mut entries = by_kind.remove(kind).unwrap_or_default();
        entries.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        entries.truncate(TOP);
        for (caller, count) in entries {
            match rva(caller) {
                Some(rva) => tracing::info!("caller log: {kind} +0x{rva:x} {count} calls"),
                None => tracing::info!("caller log: {kind} {caller:#x} {count} calls"),
            }
        }
    }
}

/// The offset of `caller` into the title image, if it lies inside it.
fn rva(caller: usize) -> Option<usize> {
    let &base = IMAGE_BASE.get()?;
    let size = IMAGE_SIZE.get().copied().unwrap_or(0);
    rva_in(caller, base, size)
}

/// [`rva`] for a known base and size (0: no size bound yet).
fn rva_in(caller: usize, base: usize, size: usize) -> Option<usize> {
    let offset = caller.checked_sub(base)?;
    if size != 0 && offset >= size {
        return None;
    }
    Some(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offset_inside_the_image_is_an_rva() {
        assert_eq!(rva_in(0x1000, 0x1000, 0x2000), Some(0));
        assert_eq!(rva_in(0x2ffe, 0x1000, 0x2000), Some(0x1ffe));
    }

    #[test]
    fn an_address_outside_the_image_is_not_an_rva() {
        assert_eq!(rva_in(0xfff, 0x1000, 0x2000), None);
        assert_eq!(rva_in(0x3000, 0x1000, 0x2000), None);
    }
}
