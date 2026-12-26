//! Where each scan of an imaging run lies on the sample (`docs/agenti/ion-image.md`): the pixel an imzML or a Bruker folder states, or the place of the
//! stage in mm. The index keeps them in `run.pixels`, and only of a file that has them: the index of any other file keeps its bytes.

use crate::idxread::{Index, ReadAt};
use crate::json::{decode_f32, encode_f32};
use crate::spechead::Terms;

/// The parameters of a scan that say its pixel: the names the reader of the open formats gives to `IMS:1000050` and `IMS:1000051`.
pub const PIXEL: [&str; 2] = ["IMS:1000050 position x", "IMS:1000051 position y"];
/// The parameters of a scan that say where the stage was, in mm.
pub const STAGE: [&str; 2] = ["stage position x (mm)", "stage position y (mm)"];

/// The places of the scans, in the order of the scan table.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Pixels {
    /// In mm (`STAGE`), else in pixels.
    pub mm: bool,
    /// x and y of each scan, `NaN` for a scan without a place; shorter than the table when the last scans have none.
    pub xy: Vec<f32>,
}

/// The parameters of a reader that say the place `x`, `y` of a scan.
pub fn place(names: [&str; 2], x: f64, y: f64) -> [(String, String); 2] {
    [
        (names[0].into(), x.to_string()),
        (names[1].into(), y.to_string()),
    ]
}

/// The place among the named values of a scan, and whether it is in mm.
fn found<'a>(all: impl Iterator<Item = (&'a str, &'a str)>) -> Option<(f32, f32, bool)> {
    let mut v = [None::<f32>; 4];
    for (name, value) in all {
        // a plain mzML gives the accession alone
        let is = |n: &str| name == n || (name.len() == 11 && n.starts_with(name));
        if let Some(i) = PIXEL.iter().chain(&STAGE).position(|n| is(n)) {
            // through `f64`: a parser of `f32` is one more in every module of a reader
            #[allow(clippy::cast_possible_truncation)]
            let x = value.trim().parse::<f64>().map(|x| x as f32);
            v[i] = x.ok().filter(|x| x.is_finite());
        }
    }
    match v {
        [Some(x), Some(y), ..] => Some((x, y, false)),
        [.., Some(x), Some(y)] => Some((x, y, true)),
        _ => None,
    }
}

impl Pixels {
    fn note(&mut self, row: usize, at: Option<(f32, f32, bool)>) {
        let Some((x, y, mm)) = at else { return };
        if self.xy.is_empty() {
            self.mm = mm;
        }
        // one file has one unit
        if self.mm == mm {
            self.xy.resize(2 * row, f32::NAN);
            self.xy.extend([x, y]);
        }
    }

    /// The place of scan `row` from the parameters its reader gives.
    pub(super) fn of_params(&mut self, row: usize, params: &[(String, String)]) {
        if !params.is_empty() {
            self.note(row, found(params.iter().map(|(k, v)| (&**k, &**v))));
        }
    }

    /// The place of scan `row` from its header.
    pub(super) fn of_terms(&mut self, row: usize, t: &Terms) {
        let all = t.0.iter().map(|t| match t.acc.as_str() {
            "" => (t.name.as_str(), t.value.as_str()),
            acc => (acc, t.value.as_str()),
        });
        self.note(row, found(all));
    }

    /// The member of `run` in the index, with its comma; empty for a file without places.
    pub(super) fn run_part(&self) -> String {
        if self.xy.is_empty() {
            return String::new();
        }
        let unit = if self.mm { "mm" } else { "px" };
        let mut s = format!(",\"pixels\":{{\"unit\":\"{unit}\",\"xy\":\"");
        encode_f32(&self.xy, &mut s);
        s + "\"}"
    }
}

impl<R: ReadAt> Index<R> {
    /// The places of the scans of an imaging run; `None` for any other file.
    pub fn pixels(&self) -> Option<Pixels> {
        let p = self.run.get("pixels")?;
        Some(Pixels {
            mm: p.get("unit")?.str()? == "mm",
            xy: decode_f32(p.get("xy")?.str()?)?,
        })
    }
}
