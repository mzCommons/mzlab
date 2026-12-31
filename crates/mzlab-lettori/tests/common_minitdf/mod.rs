//! A miniTDF folder built from invented values: tables written with `mzlab-parquet`, blocks with one raw zstd block.
use mzlab_parquet::write::{Kind, Node, TableWriter, Val};

fn table(cols: &[(&str, Kind)], rows: &[Vec<Val>]) -> Vec<u8> {
    let mut w = TableWriter::new(cols.iter().map(|c| Node::leaf(c.0, c.1)).collect());
    let mut out = Vec::new();
    for r in rows {
        assert!(w.row(&mut out, r).is_ok());
    }
    assert!(w.finish(&mut out, &[]).is_ok());
    out
}

/// A `.bin` block: length, count, the words stored by rank of their bytes in a zstd frame of one raw block.
fn block(count: u32, words: &[u32]) -> Vec<u8> {
    let d: Vec<u8> = (0..4)
        .flat_map(|r| words.iter().map(move |x| x.to_le_bytes()[r]))
        .collect();
    let n = d.len() as u32;
    let mut z = vec![0x28, 0xb5, 0x2f, 0xfd, 0xa0];
    z.extend(n.to_le_bytes());
    z.extend(&((n << 3) | 1).to_le_bytes()[..3]);
    z.extend(d);
    let mut b = (8 + z.len() as u32).to_le_bytes().to_vec();
    b.extend(count.to_le_bytes());
    b.extend(z);
    b
}

/// One survey frame of two mobility scans and one product spectrum of two peaks.
pub fn folder(msms_offset: i64) -> Vec<(&'static str, Vec<u8>)> {
    use Val::{Float, Int, Text};
    // scan 0: deltas 1 and 2 (indices 2 and 4); scan 1: delta 3 (index 4), summed with the peak of scan 0
    let survey = block(2, &[3, 4, 2, 1, 10, 2, 20, 3, 5]);
    let mut words = Vec::new();
    for mz in [150.5f64, 250.25] {
        let b = mz.to_bits();
        words.extend([b as u32, (b >> 32) as u32]);
    }
    words.extend([7.0f32.to_bits(), 9.0f32.to_bits()]);
    // the writer has no binary column: values whose bytes are ASCII make a text of the same bytes
    let axis: Vec<u8> = [2.0f64, 4.0, 8.0, 16.0, 32.0, 64.0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    let axis = String::from_utf8_lossy(&axis).into_owned();
    let ms1 = table(
        &[
            ("FrameId", Kind::I32),
            ("RetentionTime", Kind::F64),
            ("Polarity", Kind::Text),
            ("NumPeaks", Kind::I32),
            ("NumScans", Kind::I32),
            ("BinaryOffset", Kind::I64),
            ("SummedIntensities", Kind::I32),
        ],
        &[vec![
            Int(1),
            Float(60.0),
            Text("+".into()),
            Int(3),
            Int(2),
            Int(0),
            Int(35),
        ]],
    );
    let ms2 = table(
        &[
            ("Id", Kind::I32),
            ("RetentionTime", Kind::F64),
            ("MonoisotopicMz", Kind::F64),
            ("Charge", Kind::I32),
            ("NumPeaks", Kind::I32),
            ("BinaryOffset", Kind::I64),
            ("CollisionEnergy", Kind::F64),
            ("ooK0", Kind::F64),
        ],
        &[vec![
            Int(1),
            Float(60.0),
            Float(500.5),
            Int(2),
            Int(2),
            Int(msms_offset),
            Float(30.0),
            Float(1.25),
        ]],
    );
    let cal = table(&[("Axis", Kind::Text)], &[vec![Text(axis)]]);
    // 1/K0 of the two scans
    let mobility: Vec<u8> = [2.0f64, 4.0].iter().flat_map(|x| x.to_le_bytes()).collect();
    let mobility = String::from_utf8_lossy(&mobility).into_owned();
    let ramp = table(&[("Axis", Kind::Text)], &[vec![Text(mobility)]]);
    vec![
        ("a.ms2spectrum.parquet", ms2),
        ("a.ms2spectrum.bin", block(2, &words)),
        ("b.msframe.parquet", ms1),
        ("b.msframe.bin", survey),
        ("b.mzcalib.parquet", cal),
        ("b.timscalib.parquet", ramp),
    ]
}
