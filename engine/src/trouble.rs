//! 使う人にそのまま見せられる、困りごとの伝え方。
use crate::words::Text;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// 使う人が止めた
    Cancelled,
    /// 画面にそのまま出す文
    Say(Text),
}

pub type Result<T> = std::result::Result<T, Trouble>;

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Trouble::Cancelled => write!(f, "途中で止めました"),
            Trouble::Say(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for Trouble {}

impl From<std::io::Error> for Trouble {
    fn from(e: std::io::Error) -> Trouble {
        Trouble::Say(Text::same(e.to_string()))
    }
}
