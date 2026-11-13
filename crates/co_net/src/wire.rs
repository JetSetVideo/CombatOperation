//! Byte-level encoding: a growable writer and a bounds-checked reader.
//!
//! Every read returns `Result<_, DecodeError>`; nothing in the decoder indexes a
//! slice without checking, so garbage input yields an error, never a panic
//! (proved by the 100k-input fuzz test in `exploits`).
//!
//! Integers use LEB128 varints (zigzag for signed), so small deltas cost 1 byte.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Ran past the end of the buffer.
    Eof,
    /// Varint longer than its type allows.
    VarintOverflow,
    /// Packet larger than `MAX_PACKET`.
    TooLarge,
    /// Wrong magic / version.
    BadMagic,
    /// Unknown message kind or enum tag.
    BadTag,
    /// A count field exceeds its protocol limit.
    TooMany,
    /// Bytes left over after a complete message.
    Trailing,
    /// A delta refers to a baseline the receiver does not have.
    MissingBaseline,
    /// Value out of its legal range (NaN, index, ...).
    BadValue,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DecodeError {}

pub type DResult<T> = Result<T, DecodeError>;

#[derive(Default, Clone, Debug)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn with_capacity(n: usize) -> Self {
        Self { buf: Vec::with_capacity(n) }
    }
    pub fn len(&self) -> usize {
        self.buf.len()
    }
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
    pub fn clear(&mut self) {
        self.buf.clear();
    }
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i8(&mut self, v: i8) {
        self.buf.push(v as u8);
    }
    pub fn i16(&mut self, v: i16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn var(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.buf.push(b);
                return;
            }
            self.buf.push(b | 0x80);
        }
    }
    pub fn var_u32(&mut self, v: u32) {
        self.var(v as u64);
    }
    /// Zigzag-encoded signed varint.
    pub fn var_i32(&mut self, v: i32) {
        self.var(((v << 1) ^ (v >> 31)) as u32 as u64);
    }
    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }
}

#[derive(Clone, Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }
    pub fn pos(&self) -> usize {
        self.pos
    }
    fn take(&mut self, n: usize) -> DResult<&'a [u8]> {
        if self.remaining() < n {
            return Err(DecodeError::Eof);
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    pub fn u8(&mut self) -> DResult<u8> {
        Ok(self.take(1)?[0])
    }
    pub fn i8(&mut self) -> DResult<i8> {
        Ok(self.u8()? as i8)
    }
    pub fn u16(&mut self) -> DResult<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn i16(&mut self) -> DResult<i16> {
        Ok(self.u16()? as i16)
    }
    pub fn u32(&mut self) -> DResult<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn var(&mut self) -> DResult<u64> {
        let mut v: u64 = 0;
        for i in 0..10 {
            let b = self.u8()?;
            let chunk = (b & 0x7f) as u64;
            if i == 9 && chunk > 1 {
                return Err(DecodeError::VarintOverflow);
            }
            v |= chunk << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(DecodeError::VarintOverflow)
    }
    pub fn var_u32(&mut self) -> DResult<u32> {
        let v = self.var()?;
        u32::try_from(v).map_err(|_| DecodeError::VarintOverflow)
    }
    pub fn var_i32(&mut self) -> DResult<i32> {
        let u = self.var_u32()?;
        Ok(((u >> 1) as i32) ^ -((u & 1) as i32))
    }
    /// Count field bounded by `max` (protects allocation against forged counts).
    pub fn count(&mut self, max: usize) -> DResult<usize> {
        let n = self.var_u32()? as usize;
        if n > max {
            return Err(DecodeError::TooMany);
        }
        Ok(n)
    }
    pub fn finish(&self) -> DResult<()> {
        if self.remaining() != 0 {
            return Err(DecodeError::Trailing);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip_edges() {
        let vals = [0u64, 1, 127, 128, 300, u32::MAX as u64, u64::MAX];
        for v in vals {
            let mut w = Writer::default();
            w.var(v);
            let mut r = Reader::new(&w.buf);
            assert_eq!(r.var().unwrap(), v);
            r.finish().unwrap();
        }
        for v in [0i32, -1, 1, -64, 64, i32::MIN, i32::MAX] {
            let mut w = Writer::default();
            w.var_i32(v);
            assert_eq!(Reader::new(&w.buf).var_i32().unwrap(), v);
        }
        // small deltas are one byte
        let mut w = Writer::default();
        w.var_i32(-63);
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn reader_errors_not_panics() {
        assert_eq!(Reader::new(&[]).u32(), Err(DecodeError::Eof));
        assert_eq!(Reader::new(&[0xff; 11]).var(), Err(DecodeError::VarintOverflow));
        assert_eq!(Reader::new(&[0xff, 0xff, 0xff, 0xff, 0x7f]).var_u32(), Err(DecodeError::VarintOverflow));
        let mut w = Writer::default();
        w.var(1000);
        assert_eq!(Reader::new(&w.buf).count(10), Err(DecodeError::TooMany));
    }
}
