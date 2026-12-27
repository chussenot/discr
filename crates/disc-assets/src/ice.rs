//! The game's `Ice!` depacker (low-memory routine `$31a`-`$476`), ported from
//! `depack_ice` in `scripts/loriciel_depack.py`, which was proven against four
//! live captures (`reports/part13-codec.md`).
//!
//! A container is `"Ice!"`, the packed size P (header included), the depacked
//! size Q, then the packed stream. The stream is read backward from offset P
//! and the output is written backward from its end.

use std::fmt;

/// The first four bytes of a container.
pub const MAGIC: &[u8; 4] = b"Ice!";
/// Magic, packed size, depacked size.
const HEADER_LEN: usize = 12;
/// An output cannot exceed the machine's memory; a larger Q is damage.
const MAX_DEPACKED: usize = 1 << 20;

/// `$394`: escalating literal-run lengths, `(bits - 1, escape value, bias)`.
const LITERAL_STEPS: [(u32, u32, usize); 5] = [
    (1, 0x3, 1),
    (1, 0x3, 4),
    (2, 0x7, 7),
    (7, 0xFF, 14),
    (14, 0x7FFF, 269),
];
/// `$4a2`: match length, `(bits, base)` by prefix; 0 bits means none read.
const LENGTHS: [(u32, usize); 5] = [(10, 8), (2, 4), (1, 2), (0, 1), (0, 0)];
/// `$4ac`: match distance, `(bits, base)` by prefix.
const DISTANCES: [(u32, usize); 3] = [(12, 0x120), (5, 0), (8, 0x20)];

/// Why a container does not decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IceError {
    /// No 12-byte `Ice!` header.
    BadHeader,
    /// Fewer bytes than the header's packed size.
    Truncated { expected: usize, got: usize },
    /// The depacked size is larger than the machine's memory.
    BadSize { depacked: usize },
    /// The stream ran out before the output was full.
    SourceUnderrun,
    /// A copy ran outside the output.
    OutOfRange,
    /// The output is full but packed bytes are left over.
    TrailingSource { unread: usize },
}

impl fmt::Display for IceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadHeader => write!(f, "Ice!: bad or missing header"),
            Self::Truncated { expected, got } => {
                write!(f, "Ice!: container cut short ({got} of {expected} bytes)")
            }
            Self::BadSize { depacked } => write!(f, "Ice!: impossible size {depacked}"),
            Self::SourceUnderrun => write!(f, "Ice!: packed data ran out"),
            Self::OutOfRange => write!(f, "Ice!: copy outside the output"),
            Self::TrailingSource { unread } => {
                write!(f, "Ice!: {unread} packed bytes left over")
            }
        }
    }
}

impl std::error::Error for IceError {}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The packed size a container's header declares.
pub fn packed_len(blob: &[u8]) -> Result<u32, IceError> {
    if blob.len() < HEADER_LEN || !blob.starts_with(MAGIC) {
        return Err(IceError::BadHeader);
    }
    Ok(be32(&blob[4..]))
}

/// Depack one container.
///
/// The original stops as soon as the output is full. This also requires the
/// stream to be used up to the header, as it is in all 23 containers on the
/// disk, so that a damaged size is reported instead of yielding wrong bytes.
pub fn depack(blob: &[u8]) -> Result<Vec<u8>, IceError> {
    let packed = packed_len(blob)? as usize;
    let depacked = be32(&blob[8..]) as usize;
    if packed < HEADER_LEN {
        return Err(IceError::BadHeader);
    }
    let Some(src) = blob.get(..packed) else {
        return Err(IceError::Truncated {
            expected: packed,
            got: blob.len(),
        });
    };
    if depacked > MAX_DEPACKED {
        return Err(IceError::BadSize { depacked });
    }
    let mut decoder = Decoder {
        src,
        at: packed,
        bits: 0,
        out: vec![0; depacked],
        free: depacked,
    };
    decoder.run()?;
    Ok(decoder.out)
}

struct Decoder<'a> {
    src: &'a [u8],
    /// `a5`: the stream is read backward from here.
    at: usize,
    /// `d7`: bit buffer; its lowest set bit marks the refill point.
    bits: u32,
    out: Vec<u8>,
    /// Bytes still to write; the next one goes at `free - 1`.
    free: usize,
}

impl Decoder<'_> {
    /// Step `a5` back over `n` packed bytes; the header is not data.
    fn back(&mut self, n: usize) -> Result<usize, IceError> {
        if self.at < HEADER_LEN + n {
            return Err(IceError::SourceUnderrun);
        }
        self.at -= n;
        Ok(self.at)
    }

    fn byte(&mut self) -> Result<u8, IceError> {
        let at = self.back(1)?;
        Ok(self.src[at])
    }

    fn long(&mut self) -> Result<u32, IceError> {
        let at = self.back(4)?;
        Ok(be32(&self.src[at..]))
    }

    /// `$3e2`: next bit, most significant first. When the shift empties the
    /// buffer the bit shifted out was the marker: refill and mark again.
    fn bit(&mut self) -> Result<bool, IceError> {
        let mut bit = self.bits >> 31 != 0;
        self.bits <<= 1;
        if self.bits == 0 {
            let word = self.long()?;
            bit = word >> 31 != 0;
            self.bits = (word << 1) | 1;
        }
        Ok(bit)
    }

    /// `$408`: `n` bits, first one most significant.
    fn read(&mut self, n: u32) -> Result<usize, IceError> {
        let mut value = 0;
        for _ in 0..n {
            value = (value << 1) | usize::from(self.bit()?);
        }
        Ok(value)
    }

    /// Count of leading 1 bits, at most `max`.
    fn prefix(&mut self, max: usize) -> Result<usize, IceError> {
        let mut ones = 0;
        while ones < max && self.bit()? {
            ones += 1;
        }
        Ok(ones)
    }

    fn push(&mut self, byte: u8) -> Result<(), IceError> {
        self.free = self.free.checked_sub(1).ok_or(IceError::OutOfRange)?;
        self.out[self.free] = byte;
        Ok(())
    }

    /// Length of the literal run before the next match (0 = no run).
    fn literal_run(&mut self) -> Result<usize, IceError> {
        if !self.bit()? {
            return Ok(0);
        }
        if !self.bit()? {
            return Ok(1);
        }
        let mut value = 0;
        let mut bias = 0;
        for (top_bit, escape, step_bias) in LITERAL_STEPS {
            value = self.read(top_bit + 1)?;
            bias = step_bias;
            if value != escape as usize {
                break;
            }
        }
        Ok(value + bias + 1)
    }

    fn run(&mut self) -> Result<(), IceError> {
        // `$3b6`: the first long is taken as is, without adding a marker.
        self.bits = self.long()?;
        loop {
            // `$38a`-`$3b4`: the only way out is after a literal run, so the
            // flag of an (empty) last run is read even when a match filled
            // the output. The bit after it is the one `$33e` tests.
            for _ in 0..self.literal_run()? {
                let byte = self.byte()?;
                self.push(byte)?;
            }
            if self.free == 0 {
                break;
            }

            let (bits, base) = LENGTHS[4 - self.prefix(4)?];
            let extra = base + self.read(bits)?;
            let distance = if extra == 0 {
                // `$456`: two-byte matches have their own short code.
                if self.bit()? {
                    self.read(9)? + 0x40
                } else {
                    self.read(6)?
                }
            } else {
                let (bits, base) = DISTANCES[2 - self.prefix(2)?];
                base + self.read(bits)?
            };
            let mut from = self.free + 2 + extra + distance;
            for _ in 0..extra + 2 {
                if from > self.out.len() {
                    return Err(IceError::OutOfRange);
                }
                from -= 1;
                let byte = self.out[from];
                self.push(byte)?;
            }
        }
        // `$33e`: one more bit asks for the bitplane rearrangement. Of the
        // files on the disk only DECOR00.DAT sets it.
        if self.bit()? {
            scatter(&mut self.out)?;
        }
        match self.at - HEADER_LEN {
            0 => Ok(()),
            unread => Err(IceError::TrailingSource { unread }),
        }
    }
}

/// `$344`-`$36c`: over the last 32000 bytes, turn each four words of packed
/// 4-bit pixels into one word per bitplane.
fn scatter(out: &mut [u8]) -> Result<(), IceError> {
    let start = out.len().checked_sub(32000).ok_or(IceError::OutOfRange)?;
    for chunk in out[start..].as_chunks_mut::<8>().0.iter_mut().rev() {
        let mut planes = [0u16; 4];
        for i in (0..4).rev() {
            let mut word = u16::from_be_bytes([chunk[2 * i], chunk[2 * i + 1]]);
            for _ in 0..4 {
                for plane in &mut planes {
                    *plane = (*plane << 1) | (word >> 15);
                    word <<= 1;
                }
            }
        }
        for (dst, plane) in chunk.as_chunks_mut::<2>().0.iter_mut().zip(planes) {
            *dst = plane.to_be_bytes();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// Only DECOR00.DAT takes this path (checked whole by its hash), so the
    /// step alone is also checked on a made-up pattern against the value
    /// `_IceDecoder._bit_scatter` (Python) gives.
    #[test]
    fn scatter_matches_the_python_reference() {
        let mut out: Vec<u8> = (0..32008u32)
            .map(|i| (i * 37 + (i >> 8) * 11) as u8)
            .collect();
        scatter(&mut out).unwrap();
        let hex: String = Sha256::digest(&out)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            hex,
            "24e9cf34caee8f5bff01ca21a65b871adce0e3a93e120cbcf0cc67f9b0a9d6ce"
        );
    }

    #[test]
    fn short_or_foreign_input_is_refused() {
        assert_eq!(depack(b"Ice!"), Err(IceError::BadHeader));
        assert_eq!(depack(b"HABS\0\0\0\x0c\0\0\0\0"), Err(IceError::BadHeader));
        assert_eq!(
            depack(b"Ice!\0\0\0\x20\0\0\0\x01"),
            Err(IceError::Truncated {
                expected: 32,
                got: 12
            })
        );
    }
}
