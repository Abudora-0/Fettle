//! The Recycle Bin of each drive: how much it holds, and emptying it. Emptying is for good.

use serde::Serialize;
use windows::core::HSTRING;
use windows::Win32::UI::Shell::{
    SHEmptyRecycleBinW, SHQueryRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHQUERYRBINFO,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bin {
    pub letter: char,
    pub bytes: u64,
    pub count: u64,
}

fn query(letter: char) -> Option<Bin> {
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(&HSTRING::from(format!("{letter}:\\")), &mut info) }.ok()?;
    let (bytes, count) = (info.i64Size, info.i64NumItems);
    Some(Bin { letter, bytes: bytes.max(0) as u64, count: count.max(0) as u64 })
}

/// Bins that hold something.
pub fn all() -> Vec<Bin> {
    crate::drives::volumes().iter().filter_map(|v| query(v.letter)).filter(|b| b.count > 0).collect()
}

pub fn empty(letter: char) -> Result<(), String> {
    if !letter.is_ascii_uppercase() {
        return Err("Not a drive letter".into());
    }
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    unsafe { SHEmptyRecycleBinW(None, &HSTRING::from(format!("{letter}:\\")), flags) }.map_err(|e| e.message())
}
