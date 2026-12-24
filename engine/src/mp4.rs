//! MP4・MOVの目次だけを読む。映像の中身を読まずに、フレームごとの大きさ（＝動きの量の目安）が分かる。
//! 数百GBの収録でも一瞬で終わる。目次の形が違うファイルでは None を返し、呼ぶ側がほかの方法に切り替える。
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub struct Index {
    /// 圧縮後の大きさ（フレーム順）
    pub sizes: Vec<u32>,
    /// ほかのフレームに頼らず表示できるフレームか
    pub key: Vec<bool>,
    /// フレームの間隔がすべて同じか
    pub even: bool,
}

struct Parts<'a>(&'a [u8]);

impl<'a> Iterator for Parts<'a> {
    type Item = ([u8; 4], &'a [u8]);
    fn next(&mut self) -> Option<Self::Item> {
        let b = self.0;
        if b.len() < 8 {
            return None;
        }
        let mut size = u32::from_be_bytes(b[..4].try_into().ok()?) as usize;
        let kind: [u8; 4] = b[4..8].try_into().ok()?;
        let mut head = 8;
        if size == 1 {
            size = u64::from_be_bytes(b.get(8..16)?.try_into().ok()?) as usize;
            head = 16;
        } else if size == 0 {
            size = b.len();
        }
        if size < head || size > b.len() {
            return None;
        }
        self.0 = &b[size..];
        Some((kind, &b[head..size]))
    }
}

fn find<'a>(b: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    let Some((first, rest)) = path.split_first() else { return Some(b) };
    Parts(b).find(|(k, _)| k == *first).and_then(|(_, x)| find(x, rest))
}

fn u32s(b: &[u8]) -> impl Iterator<Item = u32> + '_ {
    b.chunks_exact(4).map(|c| u32::from_be_bytes(c.try_into().unwrap()))
}

fn moov(path: &Path) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut at = 0u64;
    while at + 8 <= len {
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut h = [0u8; 16];
        f.read_exact(&mut h[..8]).ok()?;
        let mut size = u32::from_be_bytes(h[..4].try_into().unwrap()) as u64;
        let mut head = 8;
        if size == 1 {
            f.read_exact(&mut h[8..16]).ok()?;
            size = u64::from_be_bytes(h[8..16].try_into().unwrap());
            head = 16;
        } else if size == 0 {
            size = len - at;
        }
        if size < head {
            return None;
        }
        if &h[4..8] == b"moov" {
            let n = size - head;
            if n > 1 << 30 {
                return None;
            }
            let mut b = vec![0u8; n as usize];
            f.read_exact(&mut b).ok()?;
            return Some(b);
        }
        at += size;
    }
    None
}

pub fn index(path: &Path) -> Option<Index> {
    let moov = moov(path)?;
    // 映像の入っている段（表紙の絵など、1フレームだけのものは除く）
    let mut best: Option<Index> = None;
    for (_, trak) in Parts(&moov).filter(|(k, _)| k == b"trak") {
        let mdia = find(trak, &[b"mdia"])?;
        if find(mdia, &[b"hdlr"]).and_then(|h| h.get(8..12)) != Some(b"vide") {
            continue;
        }
        let Some(stbl) = find(mdia, &[b"minf", b"stbl"]) else { continue };
        let Some(sizes) = sample_sizes(stbl) else { continue };
        let mut key = vec![true; sizes.len()];
        if let Some(s) = find(stbl, &[b"stss"]) {
            key.fill(false);
            for n in u32s(s.get(8..)?) {
                if let Some(k) = key.get_mut((n as usize).wrapping_sub(1)) {
                    *k = true;
                }
            }
        }
        let stts: Vec<u32> = u32s(find(stbl, &[b"stts"])?.get(8..)?).collect();
        let total: u64 = stts.chunks_exact(2).map(|c| c[0] as u64).sum();
        // 最後の1フレームだけ長さが違うのはよくあるので、ばらつきとは数えない
        let main = stts.chunks_exact(2).map(|c| c[0] as u64).max().unwrap_or(0);
        let even = total > 0 && total - main <= 1;
        if best.as_ref().is_none_or(|b| b.sizes.len() < sizes.len()) {
            best = Some(Index { sizes, key, even });
        }
    }
    best.filter(|b| b.sizes.len() > 1)
}

fn sample_sizes(stbl: &[u8]) -> Option<Vec<u32>> {
    let b = find(stbl, &[b"stsz"])?;
    let one = u32::from_be_bytes(b.get(4..8)?.try_into().ok()?);
    let n = u32::from_be_bytes(b.get(8..12)?.try_into().ok()?) as usize;
    if one != 0 {
        return Some(vec![one; n]);
    }
    let v: Vec<u32> = u32s(b.get(12..)?).take(n).collect();
    (v.len() == n).then_some(v)
}

impl Index {
    /// フレームごとの「動きの量」。単独で表示できるフレームは絵の全部を持っていて大きいので、前後から埋める。
    pub fn motion(&self) -> Vec<f32> {
        let mut v: Vec<f32> = self.sizes.iter().map(|&s| s as f32).collect();
        if self.key.iter().all(|&k| k) {
            return v;
        }
        let mut last: Option<usize> = None;
        let mut i = 0;
        while i < v.len() {
            if !self.key[i] {
                last = Some(i);
                i += 1;
                continue;
            }
            let next = (i..v.len()).find(|&j| !self.key[j]);
            let end = next.unwrap_or(v.len());
            for j in i..end {
                v[j] = match (last, next) {
                    (Some(a), Some(b)) => v[a] + (v[b] - v[a]) * (j - a) as f32 / (b - a) as f32,
                    (Some(a), None) => v[a],
                    (None, Some(b)) => v[b],
                    (None, None) => v[j],
                };
            }
            i = end;
        }
        v
    }
}
