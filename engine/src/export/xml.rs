//! XMLを書くための最小限の道具
use std::fmt::Write;

#[derive(Default, Clone)]
pub struct El {
    name: &'static str,
    attrs: Vec<(&'static str, String)>,
    pub kids: Vec<El>,
    text: Option<String>,
}

pub fn el(name: &'static str) -> El {
    El { name, ..El::default() }
}

impl El {
    pub fn a(mut self, k: &'static str, v: impl ToString) -> El {
        self.attrs.push((k, v.to_string()));
        self
    }
    /// 中身が文字だけの子を足す
    pub fn t(mut self, k: &'static str, v: impl ToString) -> El {
        self.kids.push(El { name: k, text: Some(v.to_string()), ..El::default() });
        self
    }
    pub fn c(mut self, kid: El) -> El {
        self.kids.push(kid);
        self
    }
    pub fn all(mut self, kids: impl IntoIterator<Item = El>) -> El {
        self.kids.extend(kids);
        self
    }
    /// 同じ名前の子なら、数字を入れ替える
    pub fn retime(&mut self, name: &str, v: i64) {
        if self.name == name && self.text.is_some() {
            self.text = Some(v.to_string());
        }
    }
    fn count(&self) -> usize {
        1 + self.kids.iter().map(El::count).sum::<usize>()
    }
    fn write(&self, out: &mut String, deep: usize, tick: &mut impl FnMut()) {
        let pad = " ".repeat(deep);
        let _ = write!(out, "{pad}<{}", self.name);
        for (k, v) in &self.attrs {
            let _ = write!(out, " {k}=\"{}\"", safe(v).replace('"', "&quot;"));
        }
        match (&self.text, self.kids.is_empty()) {
            (Some(t), _) => {
                let _ = writeln!(out, ">{}</{}>", safe(t), self.name);
            }
            (None, true) => out.push_str("/>\n"),
            (None, false) => {
                out.push_str(">\n");
                for k in &self.kids {
                    k.write(out, deep + 1, tick);
                }
                let _ = writeln!(out, "{pad}</{}>", self.name);
            }
        }
        tick();
    }
    pub fn page(&self) -> String {
        self.render(&mut || {})
    }

    fn render(&self, tick: &mut impl FnMut()) -> String {
        let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE {}>\n", self.name);
        self.write(&mut s, 0, tick);
        s
    }

    /// 前半は書き終えたXML要素の割合、後半は保存したバイトの割合。失敗したら100にはしない。
    pub(super) fn save<W: std::io::Write>(&self, open: impl FnOnce() -> std::io::Result<W>, mut progress: impl FnMut(u8)) -> std::io::Result<()> {
        let total = self.count();
        let (mut done, mut last) = (0, 0);
        let mut tell = |n| {
            if n > last {
                progress(n);
                last = n;
            }
        };
        let xml = self.render(&mut || {
            done += 1;
            tell((50 * done / total) as u8);
        });
        let mut file = open()?;
        let mut bytes = 0;
        for chunk in xml.as_bytes().chunks(64 * 1024) {
            file.write_all(chunk)?;
            bytes += chunk.len();
            tell(50 + (49 * bytes / xml.len()) as u8);
        }
        file.flush()?;
        tell(100);
        Ok(())
    }
}

/// XMLで意味を持つ文字を置き換える。使えない制御文字は捨てる
fn safe(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => o.push(c),
        }
    }
    o
}

/// ファイルの場所をURLにする。日本語や空白は %xx に直す
pub fn url(path: &std::path::Path, head: &str, colon: &str) -> String {
    let p = path.to_string_lossy();
    // Macではバックスラッシュもファイル名の一部。
    let p = if cfg!(windows) || p.starts_with("\\\\") || p.as_bytes().get(1) == Some(&b':') { p.replace('\\', "/") } else { p.into_owned() };
    // Windowsの長いパスの前置き（//?/）は、編集ソフトが読めないので外す
    let p = p.strip_prefix("//?/UNC/").map(|x| format!("//{x}")).unwrap_or_else(|| p.strip_prefix("//?/").unwrap_or(&p).to_string());
    let enc = |s: &str| -> String {
        s.bytes().fold(String::new(), |mut o, b| {
            if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
                o.push(b as char);
            } else {
                let _ = write!(o, "%{b:02X}");
            }
            o
        })
    };
    let b = p.as_bytes();
    if b.len() > 1 && b[1] == b':' {
        return format!("{head}/{}{colon}{}", &p[..1], enc(&p[2..]));
    }
    if let Some(rest) = p.strip_prefix("//") {
        return format!("file://{}", enc(rest)); // ネットワーク上のフォルダ
    }
    format!("{head}{}", enc(&p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn 場所の書き方() {
        #[cfg(unix)]
        assert_eq!(url(Path::new(r"/Volumes/a\b/file.mov"), "file://", ":"), "file:///Volumes/a%5Cb/file.mov");
        assert_eq!(url(Path::new("/Volumes/SSD A/カメラ1/C#1.MP4"), "file://", ":"), "file:///Volumes/SSD%20A/%E3%82%AB%E3%83%A1%E3%83%A91/C%231.MP4");
        assert_eq!(url(Path::new("C:\\素材\\a.mov"), "file://", ":"), "file:///C:/%E7%B4%A0%E6%9D%90/a.mov");
        assert_eq!(url(Path::new("\\\\?\\C:\\a.mov"), "file://localhost", "%3a"), "file://localhost/C%3a/a.mov");
        assert_eq!(url(Path::new("\\\\nas\\共有\\a.mov"), "file://", ":"), "file://nas/%E5%85%B1%E6%9C%89/a.mov");
    }

    #[test]
    fn 意味を持つ文字を置き換える() {
        let s = el("a").a("n", "x & \"y\"").t("b", "<1>").page();
        assert!(s.contains("<a n=\"x &amp; &quot;y&quot;\">") && s.contains("<b>&lt;1&gt;</b>"), "{s}");
    }
}
