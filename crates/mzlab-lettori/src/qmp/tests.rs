use super::*;

fn record(id: u32, unit: u16, mass: Option<f64>, ticks: i64, value: f64) -> Vec<u8> {
    let mut data = vec![0; 80];
    data[0] = 29;
    data[6..10].copy_from_slice(&id.to_le_bytes());
    data[44] = u8::from(mass.is_some());
    data[56] = 1;
    data[62..64].copy_from_slice(&unit.to_le_bytes());
    data[66] = 11;
    data[68] = 1;
    data[78] = 3;
    let mut offsets = vec![80u16; 8];
    for field in [
        mass.map(f64::to_le_bytes),
        Some(value.to_le_bytes()),
        Some(ticks.to_le_bytes()),
    ] {
        if let Some(bytes) = field {
            data.extend(0x80000008u32.to_le_bytes());
            data.extend([0; 8]);
            data.extend(bytes);
        }
        offsets.push(data.len() as u16);
    }
    data.extend(offsets.into_iter().rev().flat_map(u16::to_le_bytes));
    data.extend([10, 0, 255, 255, 255, 255]);
    data
}

fn database(rows: &[Vec<u8>]) -> Vec<u8> {
    let mut file = vec![0; 3 * 4096];
    file[..MAGIC.len()].copy_from_slice(MAGIC);
    let table = &mut file[4096..8192];
    table[0] = 2;
    table[16] = rows.len() as u8;
    table[45] = 29;
    let mut pos = 63 + 25 * 29;
    for i in 0..29 {
        let name = match i {
            0 => "MeasureDataHistoryID",
            1 => "DeviceComponentDataID",
            26 => "MeasureDataHistoryZDataBlob",
            27 => "MeasureDataHistoryYDataBlob",
            28 => "MeasureDataHistoryXDataBlob",
            _ => "Other",
        };
        table[pos] = (2 * name.len()) as u8;
        pos += 2;
        for byte in name.bytes() {
            table[pos] = byte;
            pos += 2;
        }
    }
    let page = &mut file[8192..];
    page[0] = 1;
    page[4] = 1;
    page[12] = rows.len() as u8;
    let mut end = 4096;
    for (i, r) in rows.iter().enumerate() {
        let start = end - r.len();
        page[start..end].copy_from_slice(r);
        page[14 + 2 * i..16 + 2 * i].copy_from_slice(&(start as u16).to_le_bytes());
        end = start;
    }
    file
}

#[test]
fn independent_clocks_and_mass_summary() {
    let bytes = database(&[
        record(9, 1, Some(40.), 600000100, 2.),
        record(2, 7, None, 300000100, 4.),
        record(1, 1, None, 600000100, 2.),
        record(1, 1, None, 100, -1.),
    ]);
    let sample = decode(&bytes, &Limits::sito()).unwrap();
    assert_eq!(sample.lost, 0);
    assert_eq!(sample.traces.len(), 2);
    let current = &sample.traces[0];
    assert_eq!(current.q1, Some(40.));
    assert_eq!(current.time, [0., 1.]);
    assert_eq!(current.intensity, [-1., 2.]);
    assert_eq!(current.unit, "ampere");
    assert_eq!(sample.traces[1].unit, "volt");
    assert_eq!(sample.traces[1].time, [0.5]);
    assert!(jet::read(&bytes, 3).is_none());
}

#[test]
fn damaged_row_and_ambiguous_mass() {
    let mut bytes = database(&[
        record(9, 1, Some(40.), 100, 2.),
        record(1, 1, None, 100, 2.),
        record(2, 1, None, 100, 2.),
        record(3, 1, None, 100, f64::NAN),
    ]);
    let sample = decode(&bytes, &Limits::sito()).unwrap();
    assert_eq!(sample.lost, 1);
    assert_eq!(sample.traces.len(), 2);
    assert!(sample.traces.iter().all(|c| c.q1.is_none()));
    bytes[4096 + 16] = 6;
    assert_eq!(decode(&bytes, &Limits::sito()).unwrap().lost, 3);
    assert!(decode(&bytes[..8192], &Limits::sito()).is_err());
}
