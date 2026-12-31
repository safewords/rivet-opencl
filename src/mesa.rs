//! What is particular to Mesa's `OpenCL` (rusticl), which AMD's cards have
//! without `ROCm`. It is the same API, but some of it does not do what it says:
//!
//! - its reader of SPIR-V and its optimiser want the kernels in a form of their
//!   own, `kernels::mesa` (what is different is in `definite.py` there);
//! - buffers may only be of certain sizes: [`buffer_len`].

use std::os::raw::c_uint;
use std::ptr::null_mut;

use super::{Card, OpenCl};

const PLATFORM_NAME: c_uint = 0x0902;

/// Whether a card's driver is Mesa's, whatever the card.
pub(super) fn runs(cl: &OpenCl, card: Card) -> bool {
    let mut name = [0u8; 64];
    let at = name.as_mut_ptr().cast();
    // SAFETY: one byte short of the buffer, so that it ends in a 0. A longer
    // name is an error, and not Mesa's.
    unsafe { (cl.platform_info)(card.platform, PLATFORM_NAME, name.len() - 1, at, null_mut()) };
    name.starts_with(b"rusticl")
}

/// The size to ask Mesa for when a buffer is to have `len` bytes.
///
/// Its driver for AMD's cards keeps what was freed, and gives it to whoever
/// next wants from two thirds of its size to all of it: also from shared memory
/// to its own use and back, though the two get their addresses in different
/// ways. (Seen with 25.2 on an RX 550; 26.1 has the same code.) So
///
/// - a shared buffer may come back for a smaller one, and all of it is mapped
///   where only the smaller has room. The next one there cannot be had.
/// - the driver may take one for its slabs, and then uses it at address 0. The
///   card stops, and can take the machine with it.
///
/// The sizes here are therefore more than 1.5 times apart, and none is within
/// 1.5 times of a slab, which has 2 or 4 MiB. That is why the step between is
/// larger. A buffer is up to half as large again as was asked for, or up to
/// 4 MiB if that was over 1.2 MiB.
pub(super) fn buffer_len(len: usize) -> usize {
    const PAGE: usize = 4096;
    const SLAB: usize = 2 << 20;
    let mut size = PAGE;
    while size < len {
        size = (size + size / 2 + PAGE).next_multiple_of(PAGE);
        if (SLAB * 2 / 3..=2 * SLAB).contains(&size) {
            size = 2 * SLAB + 16 * PAGE;
        }
    }
    size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffers_cannot_be_mixed_up() {
        let mut sizes = vec![];
        let mut len = 1;
        while len < 1 << 32 {
            let size = buffer_len(len);
            assert!(size >= len && size.is_multiple_of(4096), "{len}: {size}");
            let most = len + len / 2 + 2 * 4096;
            assert!(size <= most || size == (4 << 20) + 65536, "{len}: {size}");
            assert_eq!(buffer_len(size), size);
            sizes.push(size);
            len = size + 1;
        }
        for pair in sizes.windows(2) {
            assert!(pair[0] * 3 / 2 < pair[1], "{pair:?}");
        }
        for slab in [2 << 20, 4 << 20] {
            for &size in &sizes {
                let (less, more) = (slab.min(size), slab.max(size));
                // One of 4 MiB is aligned to that, as no shared buffer is.
                let safe = less * 3 / 2 < more || (slab == 4 << 20 && size > slab);
                assert!(safe, "{size} and a slab of {slab}");
            }
        }
    }
}
