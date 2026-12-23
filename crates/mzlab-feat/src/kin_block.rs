//! The kinetic columns of a `.mzfeat` (`kinetic-cols/1`, written by `table.kinetic_class@1` when `columns` is `on`): per row and condition the class code
//! and the numbers behind it. Row-major like `area` (index `row * conditions + condition`); an absent number is NaN, never 0. A table without the block is unchanged.

use mzlab_core::json::Value;
use mzlab_core::jsonb::{int, text, write, Obj};

/// Schema of the `"kinetic"` entry of the meta.
pub const KIN_SCHEMA: &str = "kinetic-cols/1";
/// The class of a code (`KinBlock::class`), in the order of the `kinetic-class/1` report.
pub const KIN_CLASSES: [&str; 5] = ["bell", "rising", "decreasing", "background", "unavailable"];

/// The class and numbers of every row in every condition; empty when the table has none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KinBlock {
    pub conditions: Vec<String>,
    /// Index in `KIN_CLASSES`.
    pub class: Vec<u8>,
    pub max_t0: Vec<f64>,
    pub max_blank: Vec<f64>,
    pub treated_dark: Vec<f64>,
    pub t_max: Vec<f64>,
    pub t_half: Vec<f64>,
}

impl KinBlock {
    pub fn is_empty(&self) -> bool {
        self.conditions.is_empty()
    }

    /// Rows per class, as `counts` of `kinetic-class/1`: a row has the best class (the lowest code) of its conditions. Rows are never dropped, so the counts sum to the rows.
    pub fn row_counts(&self) -> [i64; 5] {
        let mut n = [0i64; 5];
        for r in self.class.chunks(self.conditions.len().max(1)) {
            n[usize::from(r.iter().copied().min().unwrap_or(3)).min(4)] += 1;
        }
        n
    }

    /// The text of the `"kinetic"` entry of the meta; `counts` lets the list of tables show the classes without reading a column.
    pub fn meta_json(&self) -> String {
        let names = self.conditions.iter().map(|c| text(c)).collect();
        let size = if self.class.contains(&4) { 5 } else { 4 };
        let classes = KIN_CLASSES[..size].iter().map(|c| text(c)).collect();
        let counts = KIN_CLASSES
            .iter()
            .zip(self.row_counts())
            .filter(|(k, v)| **k != "unavailable" || *v > 0)
            .fold(Obj::new(), |o, (k, v)| o.put(k, int(v)))
            .done();
        write(
            &Obj::new()
                .put("schema", text(KIN_SCHEMA))
                .put("conditions", Value::Arr(names))
                .put("classes", Value::Arr(classes))
                .put("counts", counts)
                .done(),
        )
    }

    /// The block as bytes between two calls of the `.wasm` (one makes it, the other writes the table): u32 conditions, each name as u32 length + UTF-8, u32 rows, the class bytes, then the five f64 arrays, all little-endian.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut o = (self.conditions.len() as u32).to_le_bytes().to_vec();
        for c in &self.conditions {
            o.extend((c.len() as u32).to_le_bytes());
            o.extend(c.as_bytes());
        }
        o.extend((self.class.len() as u32).to_le_bytes());
        o.extend(&self.class);
        for a in self.numbers() {
            a.iter().for_each(|v| o.extend(v.to_le_bytes()));
        }
        o
    }

    /// The block of `to_bytes`; `None` when the bytes are cut short or inconsistent.
    pub fn from_bytes(b: &[u8]) -> Option<KinBlock> {
        let mut at = 0usize;
        let mut take = |n: usize| -> Option<&[u8]> {
            let s = b.get(at..at.checked_add(n)?)?;
            at += n;
            Some(s)
        };
        let u32_of = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize;
        let nc = u32_of(take(4)?);
        let mut k = KinBlock::default();
        for _ in 0..nc {
            let n = u32_of(take(4)?);
            k.conditions
                .push(String::from_utf8(take(n)?.to_vec()).ok()?);
        }
        let rows = u32_of(take(4)?);
        k.class = take(rows)?.to_vec();
        let mut col = || -> Option<Vec<f64>> {
            let s = take(rows.checked_mul(8)?)?;
            Some(
                s.chunks(8)
                    .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
                    .collect(),
            )
        };
        (k.max_t0, k.max_blank, k.treated_dark, k.t_max, k.t_half) =
            (col()?, col()?, col()?, col()?, col()?);
        (at == b.len()).then_some(k)
    }

    fn numbers(&self) -> [&Vec<f64>; 5] {
        [
            &self.max_t0,
            &self.max_blank,
            &self.treated_dark,
            &self.t_max,
            &self.t_half,
        ]
    }

    /// The conditions of a meta written by `meta_json`; `None` when the table has no such entry or another schema.
    pub fn conditions_of(meta: &Value) -> Option<Vec<String>> {
        let k = meta.get("kinetic")?;
        if k.get("schema").and_then(Value::str) != Some(KIN_SCHEMA) {
            return None;
        }
        Some(
            k.get("conditions")?
                .arr()
                .iter()
                .filter_map(|c| c.str().map(str::to_string))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_counted_by_their_best_class() {
        let k = KinBlock {
            conditions: vec!["A".into(), "B".into()],
            class: vec![3, 1, 3, 3, 2, 0, 3, 2],
            ..KinBlock::default()
        };
        assert_eq!(k.row_counts(), [1, 1, 1, 1, 0]);
        assert!(k
            .meta_json()
            .contains("\"counts\":{\"bell\":1,\"rising\":1,\"decreasing\":1,\"background\":1}"));
        assert_eq!(KinBlock::default().row_counts(), [0; 5]);
    }

    #[test]
    fn the_bytes_between_the_two_modules_give_the_block_back_and_nan_stays_nan() {
        let k = KinBlock {
            conditions: vec!["A".into(), "B ü".into()],
            class: vec![0, 3],
            max_t0: vec![1.5, f64::NAN],
            max_blank: vec![2.0, 3.0],
            treated_dark: vec![f64::NAN, 4.0],
            t_max: vec![5.0, f64::NAN],
            t_half: vec![6.0, 7.0],
        };
        let b = k.to_bytes();
        let back = KinBlock::from_bytes(&b).unwrap();
        assert_eq!(back.to_bytes(), b);
        assert!(back.max_t0[1].is_nan() && back.t_max[1].is_nan());
        assert_eq!(back.conditions, k.conditions);
        assert!(KinBlock::from_bytes(&b[..b.len() - 1]).is_none());
        assert!(KinBlock::from_bytes(&[b.as_slice(), &[0]].concat()).is_none());
        assert_eq!(
            KinBlock::from_bytes(&KinBlock::default().to_bytes()),
            Some(KinBlock::default())
        );
    }
}
