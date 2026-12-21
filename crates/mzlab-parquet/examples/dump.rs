//! `cargo run -p mzlab-parquet --example dump FILE.parquet`: per leaf column, the entries, the values and a checksum (a tool for the tests against pyarrow).
use mzlab_parquet::{Limits, ParquetFile, Values};

fn main() {
    let path = std::env::args().nth(1).expect("a file");
    let data = std::fs::read(&path).expect("read");
    let mut f = ParquetFile::open(data, Limits::default()).expect("open");
    println!(
        "rows {} groups {}",
        f.meta.num_rows,
        f.meta.row_groups.len()
    );
    for l in 0..f.meta.leaves.len() {
        let (mut entries, mut vals, mut sum, mut nulls) = (0usize, 0usize, 0f64, 0usize);
        for g in 0..f.meta.row_groups.len() {
            let c = f
                .read_chunk(g, l)
                .unwrap_or_else(|e| panic!("{} g{g}: {e}", f.meta.leaves[l].path.join(".")));
            entries += c.entries;
            vals += c.values.len();
            nulls += (0..c.entries).filter(|i| !c.is_valid(*i)).count();
            sum += match &c.values {
                Values::F64(v) => v.iter().sum::<f64>(),
                Values::F32(v) => v.iter().map(|x| f64::from(*x)).sum(),
                Values::I32(v) => v.iter().map(|x| f64::from(*x)).sum(),
                Values::I64(v) => v.iter().map(|x| *x as f64).sum(),
                Values::Bool(v) => v.iter().filter(|b| **b).count() as f64,
                Values::Bytes(b) => b.data.len() as f64,
            };
        }
        println!(
            "{} entries={entries} values={vals} nulls={nulls} sum={sum:.6}",
            f.meta.leaves[l].path.join(".")
        );
    }
}
