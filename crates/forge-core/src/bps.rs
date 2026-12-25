//! BPS patches (byuu's "beat" format), the format players already use with
//! Rom Patcher JS, Flips and SeCaVa's web patcher.
//!
//! The encoder looks for copies from the original ROM and from earlier parts of
//! the new ROM, so data the engine moved around costs a few bytes, not the
//! whole block.

use crate::error::{ForgeError, Result};

const SOURCE_READ: u64 = 0;
const TARGET_READ: u64 = 1;
const SOURCE_COPY: u64 = 2;
const TARGET_COPY: u64 = 3;

/// Shortest copy worth encoding.
const MIN_MATCH: usize = 16;
const HASH_BITS: u32 = 22;

fn write_num(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let x = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(0x80 | x);
            return;
        }
        out.push(x);
        n -= 1;
    }
}

fn read_num(p: &[u8], i: &mut usize) -> Result<u64> {
    let mut n: u64 = 0;
    let mut shift: u64 = 1;
    loop {
        let b = *p.get(*i).ok_or_else(|| ForgeError::new("bps_corrupt", "truncated number"))?;
        *i += 1;
        n += (b as u64 & 0x7f) * shift;
        if b & 0x80 != 0 {
            return Ok(n);
        }
        shift <<= 7;
        n += shift;
    }
}

fn write_signed(out: &mut Vec<u8>, v: i64) {
    write_num(out, (v.unsigned_abs() << 1) | (v < 0) as u64);
}

fn hash(w: &[u8]) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in &w[..MIN_MATCH] {
        h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    }
    (h >> (64 - HASH_BITS)) as usize
}

fn common_len(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

struct Encoder<'a> {
    out: Vec<u8>,
    target: &'a [u8],
    literal_start: Option<usize>,
    source_rel: i64,
    target_rel: i64,
}

impl Encoder<'_> {
    fn action(&mut self, cmd: u64, len: usize) {
        write_num(&mut self.out, ((len as u64 - 1) << 2) | cmd);
    }

    fn flush_literal(&mut self, upto: usize) {
        if let Some(start) = self.literal_start.take() {
            self.action(TARGET_READ, upto - start);
            self.out.extend_from_slice(&self.target[start..upto]);
        }
    }
}

/// Creates a patch that turns `source` into `target`.
pub fn create(source: &[u8], target: &[u8], metadata: &str) -> Vec<u8> {
    let mut e = Encoder { out: b"BPS1".to_vec(), target, literal_start: None, source_rel: 0, target_rel: 0 };
    write_num(&mut e.out, source.len() as u64);
    write_num(&mut e.out, target.len() as u64);
    write_num(&mut e.out, metadata.len() as u64);
    e.out.extend_from_slice(metadata.as_bytes());

    let size = 1usize << HASH_BITS;
    // Positions + 1 (0 = empty).
    let mut src_table = vec![0u32; size];
    if source.len() >= MIN_MATCH {
        for p in (0..=source.len() - MIN_MATCH).rev() {
            src_table[hash(&source[p..])] = p as u32 + 1;
        }
    }
    let mut tgt_table = vec![0u32; size];
    let mut indexed = 0usize; // target positions < indexed are in tgt_table

    let mut o = 0usize;
    while o < target.len() {
        // Same bytes at the same place: cheapest action of all.
        let same = if o < source.len() { common_len(&source[o..], &target[o..]) } else { 0 };
        if same >= 4 {
            e.flush_literal(o);
            e.action(SOURCE_READ, same);
            o += same;
            continue;
        }
        let mut best: Option<(u64, usize, usize)> = None; // (cmd, from, len)
        if o + MIN_MATCH <= target.len() {
            while indexed < o {
                if indexed + MIN_MATCH <= target.len() {
                    tgt_table[hash(&target[indexed..])] = indexed as u32 + 1;
                }
                indexed += 1;
            }
            let h = hash(&target[o..]);
            if let Some(s) = (src_table[h] as usize).checked_sub(1) {
                let len = common_len(&source[s..], &target[o..]);
                if len >= MIN_MATCH {
                    best = Some((SOURCE_COPY, s, len));
                }
            }
            if let Some(t) = (tgt_table[h] as usize).checked_sub(1) {
                let len = common_len(&target[t..], &target[o..]);
                if len >= MIN_MATCH && best.map_or(true, |b| len > b.2) {
                    best = Some((TARGET_COPY, t, len));
                }
            }
        }
        match best {
            Some((cmd, from, len)) => {
                e.flush_literal(o);
                e.action(cmd, len);
                if cmd == SOURCE_COPY {
                    write_signed(&mut e.out, from as i64 - e.source_rel);
                    e.source_rel = (from + len) as i64;
                } else {
                    write_signed(&mut e.out, from as i64 - e.target_rel);
                    e.target_rel = (from + len) as i64;
                }
                o += len;
            }
            None => {
                if e.literal_start.is_none() {
                    e.literal_start = Some(o);
                }
                o += 1;
            }
        }
    }
    e.flush_literal(target.len());

    let mut out = e.out;
    out.extend_from_slice(&crc32fast::hash(source).to_le_bytes());
    out.extend_from_slice(&crc32fast::hash(target).to_le_bytes());
    let patch_crc = crc32fast::hash(&out);
    out.extend_from_slice(&patch_crc.to_le_bytes());
    out
}

fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Applies a patch, checking all three checksums.
pub fn apply(source: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
    if patch.len() < 19 || &patch[..4] != b"BPS1" {
        return Err(ForgeError::new("bps_corrupt", "not a BPS patch"));
    }
    let foot = &patch[patch.len() - 12..];
    if crc32fast::hash(&patch[..patch.len() - 4]) != le32(&foot[8..]) {
        return Err(ForgeError::new("bps_corrupt", "patch checksum"));
    }
    if crc32fast::hash(source) != le32(&foot[..4]) {
        return Err(ForgeError::new("bps_wrong_source", format!("{:08X}", le32(&foot[..4]))));
    }
    let mut i = 4;
    let _src_size = read_num(patch, &mut i)?;
    let tgt_size = read_num(patch, &mut i)? as usize;
    let meta = read_num(patch, &mut i)? as usize;
    i += meta;
    let end = patch.len() - 12;
    let mut out = vec![0u8; tgt_size];
    let (mut o, mut srel, mut trel) = (0usize, 0i64, 0i64);
    let bad = || ForgeError::new("bps_corrupt", "action out of range");
    while i < end {
        let d = read_num(patch, &mut i)?;
        let len = (d >> 2) as usize + 1;
        if o + len > tgt_size {
            return Err(bad());
        }
        match d & 3 {
            SOURCE_READ => out[o..o + len].copy_from_slice(source.get(o..o + len).ok_or_else(bad)?),
            TARGET_READ => {
                out[o..o + len].copy_from_slice(patch.get(i..i + len).ok_or_else(bad)?);
                i += len;
            }
            cmd => {
                let v = read_num(patch, &mut i)?;
                let delta = if v & 1 == 1 { -((v >> 1) as i64) } else { (v >> 1) as i64 };
                if cmd == SOURCE_COPY {
                    srel += delta;
                    let s = usize::try_from(srel).map_err(|_| bad())?;
                    out[o..o + len].copy_from_slice(source.get(s..s + len).ok_or_else(bad)?);
                    srel += len as i64;
                } else {
                    trel += delta;
                    let t = usize::try_from(trel).map_err(|_| bad())?;
                    if t >= o {
                        return Err(bad());
                    }
                    for k in 0..len {
                        out[o + k] = out[t + k]; // may overlap: byte by byte
                    }
                    trel += len as i64;
                }
            }
        }
        o += len;
    }
    if crc32fast::hash(&out) != le32(&foot[4..8]) {
        return Err(ForgeError::new("bps_corrupt", "result checksum"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as u8
            })
            .collect()
    }

    #[test]
    fn roundtrip_with_moves_edits_and_growth() {
        let source = noise(200_000, 7);
        let mut target = source.clone();
        target[1000..1010].copy_from_slice(b"HOLA MUNDO");
        // Engine moved a block: copy from elsewhere in the source.
        let moved = source[50_000..60_000].to_vec();
        target[120_000..130_000].copy_from_slice(&moved);
        // ROM grew, with a repeated block and padding.
        target.extend_from_slice(&source[10_000..30_000]);
        target.extend(std::iter::repeat(0xff).take(50_000));
        let patch = create(&source, &target, "SeCaVa Forge");
        assert_eq!(apply(&source, &patch).unwrap(), target);
        assert!(patch.len() < 2_000, "patch too big: {}", patch.len());
    }

    #[test]
    fn roundtrip_unrelated_data() {
        let source = noise(5_000, 1);
        let target = noise(7_000, 2);
        let patch = create(&source, &target, "");
        assert_eq!(apply(&source, &patch).unwrap(), target);
    }

    #[test]
    fn rejects_wrong_source() {
        let patch = create(b"original rom bytes 0123456789", b"changed rom bytes", "");
        let err = apply(b"another rom", &patch).unwrap_err();
        assert_eq!(err.code, "bps_wrong_source");
    }
}
