//! Shared: centroid MS1 spectra whose total ion current may be missing.

pub fn b64(v: &[f64]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= c.len() {
                s.push(T[((n >> (18 - 6 * k)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

pub fn spectrum(i: usize, tic: Option<f64>, mz: &[f64], it: &[f64]) -> String {
    let t = tic.map_or(String::new(), |v| {
        format!(
            r#"<cvParam cvRef="MS" accession="MS:1000285" name="total ion current" value="{v}"/>"#
        )
    });
    let arr = |acc: &str, nm: &str, v: &[f64]| {
        format!(
            r#"<binaryDataArray encodedLength="0"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="{acc}" name="{nm}"/><binary>{}</binary></binaryDataArray>"#,
            b64(v)
        )
    };
    format!(
        r#"<spectrum index="{i}" id="scan={}" defaultArrayLength="{}"><cvParam cvRef="MS" accession="MS:1000511" name="ms level" value="1"/><cvParam cvRef="MS" accession="MS:1000127" name="centroid spectrum"/><cvParam cvRef="MS" accession="MS:1000130" name="positive scan"/>{t}<scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList><binaryDataArrayList count="2">{}{}</binaryDataArrayList></spectrum>"#,
        i + 1,
        mz.len(),
        0.5 * (i + 1) as f64,
        arr("MS:1000514", "m/z array", mz),
        arr("MS:1000515", "intensity array", it)
    )
}
