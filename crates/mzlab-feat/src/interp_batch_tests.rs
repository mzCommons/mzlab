use super::*;
use crate::interp::store::append;
use crate::recipe::Recipe;
use crate::store::{write_table, Slice};
use crate::table::Aligned;

struct Count<'a> {
    bytes: &'a [u8],
    calls: usize,
}

impl ReadAt for Count<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.calls += 1;
        Slice(self.bytes).read_at(off, buf)
    }
}

#[test]
fn all_interpretations_round_trip_in_reverse_order() {
    let base = write_table(
        &Aligned::with_capacity(1, 0),
        &Recipe::default(),
        &Default::default(),
    );
    let data: Vec<_> = (1..=10000)
        .map(|id| (id, format!(r#"{{"id":{id}}}"#)))
        .collect();
    let mut bytes = Vec::new();
    append(
        &mut Slice(&base),
        base.len() as u64,
        &mut bytes,
        r#"{"version":1}"#,
        &data,
    )
    .unwrap();
    let size = bytes.len() as u64;
    let mut src = Count {
        bytes: &bytes,
        calls: 0,
    };
    let rows = Rows::open(&mut src, size).unwrap().unwrap();
    let start = src.calls;
    for (id, text) in data.iter().rev() {
        assert_eq!(rows.text(&mut src, size, *id).unwrap().as_ref(), Some(text));
    }
    assert_eq!(rows.text(&mut src, size, 0).unwrap(), None);
    assert_eq!(src.calls - start, data.len());
    assert!(rows.text(&mut src, rows.start, 1).is_err());
    let (_, offset) = rows.open.entry("interp_off", "u32").unwrap();
    let second = offset as usize + 4;
    bytes[second..second + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Rows::open(&mut Slice(&bytes), size).is_err());
}
