//! フレームレートとタイムコードの計算。時刻は、できるだけ整数か分数のまま扱う。
use serde::{Deserialize, Serialize};
use std::fmt;

/// 1秒あたりのフレーム数。59.94は 60000/1001 のように分数で持つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rate {
    pub num: i64,
    pub den: i64,
}

const STANDARD: [Rate; 13] = [
    Rate { num: 24000, den: 1001 },
    Rate { num: 24, den: 1 },
    Rate { num: 25, den: 1 },
    Rate { num: 30000, den: 1001 },
    Rate { num: 30, den: 1 },
    Rate { num: 48000, den: 1001 },
    Rate { num: 48, den: 1 },
    Rate { num: 50, den: 1 },
    Rate { num: 60000, den: 1001 },
    Rate { num: 60, den: 1 },
    Rate { num: 100, den: 1 },
    Rate { num: 120000, den: 1001 },
    Rate { num: 120, den: 1 },
];

impl Rate {
    pub fn fps(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    /// タイムコードの1秒に入るフレームの番号の数（59.94なら60）
    pub fn base(self) -> i64 {
        (self.num + self.den / 2) / self.den
    }

    pub fn ntsc(self) -> bool {
        self.den != 1
    }

    /// 測った値を、いちばん近い規格のフレームレートにそろえる。29.97と30.00（差0.1%）は別物として扱う。
    pub fn snap(fps: f64) -> Option<Rate> {
        STANDARD.into_iter().find(|r| (fps / r.fps() - 1.0).abs() < 0.0004)
    }

    /// 「1080p59.94」「5994」「29.97」のような書き方から読む
    pub fn parse(s: &str) -> Option<Rate> {
        let v: f64 = s.parse().ok()?;
        let v = if v > 1000.0 { v / 100.0 } else { v };
        // 23.98 や 59.94 は丸めた表記なので、分数の値に直す
        STANDARD.into_iter().find(|r| (v - r.fps()).abs() < 0.006)
    }

    pub fn label(self) -> String {
        if self.ntsc() { format!("{:.2}", self.fps()) } else { format!("{}", self.num) }
    }
}

/// タイムコードとフレーム数を行き来する時計。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clock {
    pub rate: Rate,
    pub drop: bool,
}

impl Clock {
    pub fn new(rate: Rate, drop: bool) -> Clock {
        Clock { rate, drop: drop && rate.ntsc() && rate.base() % 30 == 0 }
    }

    /// 1分ごとに飛ばす番号の数（59.94なら4、29.97なら2）
    fn skip(self) -> i64 {
        if self.drop { self.rate.base() / 15 } else { 0 }
    }

    pub fn day(self) -> i64 {
        self.rate.base() * 86400 - self.skip() * (1440 - 144)
    }

    pub fn frame(self, tc: &str) -> Option<i64> {
        let mut it = tc.split([':', ';', '.', ',']).map(|x| x.trim().parse::<i64>());
        let (h, m, s, f) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
        if it.next().is_some() || m > 59 || s > 59 || h < 0 || m < 0 || s < 0 || f < 0 {
            return None;
        }
        if f >= self.rate.base() || (s == 0 && m % 10 != 0 && f < self.skip()) {
            return None;
        }
        let t = h.checked_mul(60)?.checked_add(m)?;
        let frames = t.checked_mul(60)?.checked_add(s)?.checked_mul(self.rate.base())?;
        Some(frames.checked_add(f)? - self.skip() * (t - t / 10))
    }

    pub fn tc(self, n: i64) -> String {
        let (base, skip) = (self.rate.base(), self.skip());
        let mut n = n.rem_euclid(self.day());
        if self.drop {
            let (ten, one) = (base * 600 - skip * 9, base * 60 - skip);
            let (d, r) = (n / ten, n % ten);
            n += skip * 9 * d + if r >= skip { skip * ((r - skip) / one) } else { 0 };
        }
        let (s, f) = (n / base, n % base);
        let sep = if self.drop { ';' } else { ':' };
        format!("{:02}:{:02}:{:02}{}{:02}", s / 3600 % 24, s / 60 % 60, s % 60, sep, f)
    }
}

/// 分数の秒。FCPXMLの時刻をずれなく書くために使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sec {
    num: i128,
    den: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

impl Sec {
    pub const ZERO: Sec = Sec { num: 0, den: 1 };

    pub fn new(num: i128, den: i128) -> Sec {
        let g = gcd(num, den).max(1);
        let sign = if den < 0 { -1 } else { 1 };
        Sec { num: sign * num / g, den: sign * den / g }
    }

    /// n フレームぶんの長さ
    pub fn frames(n: i64, rate: Rate) -> Sec {
        Sec::new(n as i128 * rate.den as i128, rate.num as i128)
    }
}

impl std::ops::Add for Sec {
    type Output = Sec;
    fn add(self, o: Sec) -> Sec {
        Sec::new(self.num * o.den + o.num * self.den, self.den * o.den)
    }
}

impl fmt::Display for Sec {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.den == 1 { write!(f, "{}s", self.num) } else { write!(f, "{}/{}s", self.num, self.den) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const P60: Rate = Rate { num: 60000, den: 1001 };

    #[test]
    fn ドロップフレームの行き来() {
        let c = Clock::new(P60, true);
        for tc in ["14:03:20;12", "00:01:00;04", "00:10:00;00", "23:59:59;59", "00:00:59;59"] {
            assert_eq!(c.tc(c.frame(tc).unwrap()), tc);
        }
        assert_eq!(c.frame("14:04:00;00"), None);
        assert_eq!(c.frame("14:04:00;03"), None);
        assert_eq!(c.frame("14:04:01;60"), None);
        assert_eq!(c.frame("00:01:00;04").unwrap(), c.frame("00:00:59;59").unwrap() + 1);
        assert_eq!(c.frame("01:00:00;00").unwrap(), 215784);
        let c = Clock::new(Rate { num: 30000, den: 1001 }, true);
        assert_eq!(c.frame("01:00:00;00").unwrap(), 107892);
        assert_eq!(c.frame("00:01:00;02").unwrap() - c.frame("00:00:59;29").unwrap(), 1);
    }

    #[test]
    fn どのフレームも往復で同じになる() {
        for (r, d) in [(P60, true), (P60, false), (Rate { num: 25, den: 1 }, false), (Rate { num: 30000, den: 1001 }, true)] {
            let c = Clock::new(r, d);
            for n in (0..c.day()).step_by(1009) {
                assert_eq!(c.frame(&c.tc(n)).unwrap(), n);
            }
        }
    }

    #[test]
    fn フレームレートの読み方() {
        assert_eq!(Rate::parse("59.94"), Some(P60));
        assert_eq!(Rate::parse("5994"), Some(P60));
        assert_eq!(Rate::parse("23.98"), Some(Rate { num: 24000, den: 1001 }));
        assert_eq!(Rate::parse("60"), Some(Rate { num: 60, den: 1 }));
        assert_eq!(Rate::snap(29.97003), Some(Rate { num: 30000, den: 1001 }));
        assert_eq!(Rate::snap(30.0), Some(Rate { num: 30, den: 1 }));
        assert_eq!(Rate::snap(27.3), None);
    }

    #[test]
    fn 分数の秒() {
        assert_eq!(Sec::frames(1, P60).to_string(), "1001/60000s");
        assert_eq!((Sec::frames(60000, P60) + Sec::ZERO).to_string(), "1001s");
    }
}
