//! libdeflate's whole-buffer zlib decompression (libdeflate 1.27, Eric
//! Biggers, MIT), built from its source folder by `build.rs`, behind a small
//! safe type: one decompressor per thread.
//!
//! Port of skuza-oss/vodka `crates/larp-deflate/src/lib.rs` (682324b), GPL-3.0.

use std::ffi::c_void;

unsafe extern "C" {
    fn libdeflate_alloc_decompressor() -> *mut c_void;
    fn libdeflate_free_decompressor(d: *mut c_void);
    fn libdeflate_zlib_decompress_ex(
        d: *mut c_void,
        input: *const c_void,
        in_nbytes: usize,
        out: *mut c_void,
        out_nbytes_avail: usize,
        actual_in_nbytes_ret: *mut usize,
        actual_out_nbytes_ret: *mut usize,
    ) -> i32;
}

/// What a decompression ended with (`enum libdeflate_result`): 1 bad data,
/// 2 short output (not given when the actual size is asked for), 3
/// insufficient space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error(pub i32);

/// A decompressor (a few KB of tables); not shared between threads.
pub struct Decompressor(*mut c_void);

impl Decompressor {
    /// A new decompressor; None when out of memory.
    pub fn new() -> Option<Decompressor> {
        // SAFETY: a plain call; null when out of memory.
        let d = unsafe { libdeflate_alloc_decompressor() };
        (!d.is_null()).then_some(Decompressor(d))
    }

    /// Decompresses the zlib stream at the start of `input` into `out`: the
    /// bytes written (the stream may be shorter than `out`; bytes after the
    /// stream in `input` are left alone). Its Adler-32 is checked.
    pub fn zlib(&mut self, input: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        let (mut used, mut written) = (0usize, 0usize);
        // SAFETY: a live decompressor; the input and output hold what is passed.
        let r = unsafe {
            libdeflate_zlib_decompress_ex(
                self.0,
                input.as_ptr().cast(),
                input.len(),
                out.as_mut_ptr().cast(),
                out.len(),
                &mut used,
                &mut written,
            )
        };
        if r == 0 { Ok(written) } else { Err(Error(r)) }
    }
}

impl Drop for Decompressor {
    fn drop(&mut self) {
        // SAFETY: the decompressor this owns.
        unsafe { libdeflate_free_decompressor(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // zlib of b"hello hello hello hello" (level 9), checked against the
    // bytes and against short and bad input.
    const HELLO: &[u8] = &[
        0x78, 0xda, 0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x27, 0x01, 0x68, 0x03, 0x08, 0xb1,
    ];

    #[test]
    fn should_inflate_a_zlib_stream() {
        let mut d = Decompressor::new().expect("decompressor");
        let mut out = [0u8; 64];
        let n = d.zlib(HELLO, &mut out).expect("valid stream");
        assert_eq!(&out[..n], b"hello hello hello hello");
    }

    #[test]
    fn should_refuse_short_output_and_bad_data() {
        let mut d = Decompressor::new().expect("decompressor");
        let mut small = [0u8; 4];
        assert_eq!(d.zlib(HELLO, &mut small), Err(Error(3)));
        let mut bad = HELLO.to_vec();
        bad[5] ^= 0xff;
        let mut out = [0u8; 64];
        assert!(d.zlib(&bad, &mut out).is_err());
    }
}
