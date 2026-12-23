//! Reads the few things the checks need from Windows programs and DLLs: their version, when they
//! were built, and the names (and data) they share. Only reads bytes; nothing is ever run.

use std::{collections::HashMap, fs, path::Path};

/// Bigger files aren't read whole.
const MAX: u64 = 400 * 1024 * 1024;

pub struct Pe {
    b: Vec<u8>,
    /// (address in memory, size in memory, place in the file, size in the file, name)
    sections: Vec<(u32, u32, u32, u32, [u8; 8])>,
    /// When it was built (seconds since 1970; some builds put something else here).
    pub built: u32,
    exports_at: u32,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?))
}

pub fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?))
}

impl Pe {
    pub fn read(path: &Path) -> Option<Pe> {
        if fs::metadata(path).ok()?.len() > MAX {
            return None;
        }
        Pe::parse(fs::read(path).ok()?)
    }

    pub fn parse(b: Vec<u8>) -> Option<Pe> {
        if b.get(..2)? != b"MZ" {
            return None;
        }
        let pe = u32_at(&b, 0x3c)? as usize;
        if b.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
            return None;
        }
        let count = u16_at(&b, pe + 6)? as usize;
        let built = u32_at(&b, pe + 8)?;
        let opt_size = u16_at(&b, pe + 20)? as usize;
        let opt = pe + 24;
        // The export table is the first of the data directories.
        let dirs = opt + if u16_at(&b, opt)? == 0x20b { 112 } else { 96 };
        let exports_at = u32_at(&b, dirs).unwrap_or(0);
        let mut sections = vec![];
        for i in 0..count.min(96) {
            let s = opt + opt_size + i * 40;
            let name: [u8; 8] = b.get(s..s + 8)?.try_into().ok()?;
            sections.push((u32_at(&b, s + 12)?, u32_at(&b, s + 8)?, u32_at(&b, s + 20)?, u32_at(&b, s + 16)?, name));
        }
        Some(Pe { b, sections, built, exports_at })
    }

    /// The bytes at an address in memory, up to `len` of them.
    pub fn at(&self, rva: u32, len: usize) -> Option<&[u8]> {
        let (va, _, raw, size, _) = *self.sections.iter().find(|(va, vs, _, rs, _)| rva >= *va && rva < va.saturating_add((*vs).max(*rs)))?;
        let off = rva - va;
        if off >= size {
            return None;
        }
        let start = raw as usize + off as usize;
        let end = (start + len).min(raw as usize + size as usize).min(self.b.len());
        self.b.get(start..end)
    }

    /// Shared names and their addresses.
    pub fn exports(&self) -> HashMap<String, u32> {
        let mut out = HashMap::new();
        let Some(dir) = (self.exports_at != 0).then(|| self.at(self.exports_at, 40)).flatten().filter(|d| d.len() == 40) else { return out };
        let (n, funcs, names, ords) = (u32_at(dir, 24).unwrap_or(0).min(20_000), u32_at(dir, 28).unwrap_or(0), u32_at(dir, 32).unwrap_or(0), u32_at(dir, 36).unwrap_or(0));
        for i in 0..n {
            let one = || {
                let name = self.at(u32_at(self.at(names.checked_add(i * 4)?, 4)?, 0)?, 256)?;
                let ord = u16_at(self.at(ords.checked_add(i * 2)?, 2)?, 0)? as u32;
                let f = u32_at(self.at(funcs.checked_add(ord * 4)?, 4)?, 0)?;
                Some((String::from_utf8_lossy(name.split(|b| *b == 0).next()?).into_owned(), f))
            };
            if let Some((k, v)) = one() {
                out.insert(k, v);
            }
        }
        out
    }

    /// The file version (1.6.1170.0) from its version resource.
    pub fn version(&self) -> Option<[u16; 4]> {
        let (_, _, raw, size, _) = *self.sections.iter().find(|s| s.4.starts_with(b".rsrc"))?;
        let rsrc = self.b.get(raw as usize..(raw as usize + size as usize).min(self.b.len()))?;
        let i = rsrc.windows(4).position(|w| w == [0xbd, 0x04, 0xef, 0xfe])?;
        let (hi, lo) = (u32_at(rsrc, i + 8)?, u32_at(rsrc, i + 12)?);
        Some([(hi >> 16) as u16, hi as u16, (lo >> 16) as u16, lo as u16])
    }

    /// The text is somewhere in the file, as plain or wide characters, capitals ignored.
    pub fn mentions(&self, what: &str) -> bool {
        let plain = what.to_ascii_lowercase().into_bytes();
        let wide: Vec<u8> = plain.iter().flat_map(|c| [*c, 0]).collect();
        let has = |w: &[u8]| self.b.windows(w.len()).any(|x| x[0].eq_ignore_ascii_case(&w[0]) && x.eq_ignore_ascii_case(w));
        has(&plain) || has(&wide)
    }
}

/// A small made-up DLL for tests: exports (name → data) and a version.
#[cfg(test)]
pub fn made_up(built: u32, version: [u16; 4], exports: &[(&str, Vec<u8>)], text: &str) -> Vec<u8> {
    let mut b = vec![0u8; 0x400];
    b[..2].copy_from_slice(b"MZ");
    b[0x3c] = 0x80;
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    b[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    b[0x88..0x8c].copy_from_slice(&built.to_le_bytes());
    b[0x94..0x96].copy_from_slice(&240u16.to_le_bytes());
    b[0x98..0x9a].copy_from_slice(&0x20bu16.to_le_bytes());
    // .rdata at 0x1000: the export table, then names and data. .rsrc after it.
    let base = 0x1000u32;
    let mut d = vec![0u8; 40];
    let n = exports.len() as u32;
    let (funcs, names, ords) = (40, 40 + n * 4, 40 + n * 8);
    d.resize((40 + n * 10) as usize, 0);
    d[24..28].copy_from_slice(&n.to_le_bytes());
    for (i, v) in [(28, funcs), (32, names), (36, ords)] {
        d[i..i + 4].copy_from_slice(&(base + v).to_le_bytes());
    }
    for (i, (name, data)) in exports.iter().enumerate() {
        let at = d.len() as u32 + base;
        d.extend(name.as_bytes());
        d.push(0);
        let data_at = d.len() as u32 + base;
        d.extend(data);
        d.push(0);
        d[(names as usize + i * 4)..(names as usize + i * 4 + 4)].copy_from_slice(&at.to_le_bytes());
        d[(funcs as usize + i * 4)..(funcs as usize + i * 4 + 4)].copy_from_slice(&data_at.to_le_bytes());
        d[(ords as usize + i * 2)..(ords as usize + i * 2 + 2)].copy_from_slice(&(i as u16).to_le_bytes());
    }
    d.extend(text.as_bytes());
    let mut r = vec![0u8; 16];
    r.extend([0xbd, 0x04, 0xef, 0xfe]);
    r.extend(0x10000u32.to_le_bytes());
    r.extend((((version[0] as u32) << 16) | version[1] as u32).to_le_bytes());
    r.extend((((version[2] as u32) << 16) | version[3] as u32).to_le_bytes());
    b[0x98 + 112..0x98 + 116].copy_from_slice(&base.to_le_bytes());
    let sect = 0x98 + 240;
    for (i, (name, va, raw, len)) in [(&b".rdata\0\0"[..], base, 0x400u32, d.len() as u32), (&b".rsrc\0\0\0"[..], 0x100000, 0x400 + d.len() as u32, r.len() as u32)].into_iter().enumerate() {
        let s = sect + i * 40;
        b[s..s + 8].copy_from_slice(name);
        for (o, v) in [(8, len), (12, va), (16, len), (20, raw)] {
            b[s + o..s + o + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    b.extend(d);
    b.extend(r);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_versions_exports_and_text_and_survives_nonsense() {
        let b = made_up(77, [1, 6, 1170, 0], &[("SKSEPlugin_Load", vec![1]), ("SKSEPlugin_Version", vec![9, 8, 7])], "Data/SKSE/Plugins/versionlib-{}.bin");
        let p = Pe::parse(b.clone()).unwrap();
        assert_eq!((p.built, p.version()), (77, Some([1, 6, 1170, 0])));
        let e = p.exports();
        assert_eq!(e.len(), 2);
        assert_eq!(p.at(e["SKSEPlugin_Version"], 3).unwrap(), &[9, 8, 7]);
        assert!(p.mentions("VersionLib-") && !p.mentions("nothing like it"));
        // Cut short or scrambled: no answer, never a crash.
        for cut in [0, 1, 2, 0x3e, 0x81, 0x99, 0x200, 0x410, b.len() - 3] {
            if let Some(p) = Pe::parse(b[..cut].to_vec()) {
                let _ = (p.exports(), p.version(), p.at(u32::MAX, 10));
            }
        }
        for i in (0..b.len()).step_by(3) {
            let mut c = b.clone();
            c[i] = 0xff;
            if let Some(p) = Pe::parse(c) {
                let _ = (p.exports(), p.version());
            }
        }
    }
}
