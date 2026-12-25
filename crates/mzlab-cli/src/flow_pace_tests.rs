//! Progress of the native index build (`flow_pace::build_index_with`) and of `write_mzml_with`: monotone, at most one report per 1 %, ends at the total, and
//! the file made is the same bytes as without a callback.

use mzlab_core::mzmlwrite::Options;
use mzlab_core::readers_mzml::Peaks;
use mzlab_core::spectrum_type::SpectrumType;

use crate::convert_fixtures::{folder, makers, wiff};

fn well_formed(seen: &[(usize, usize)]) {
    assert!(
        seen.len() <= 101 && seen.windows(2).all(|w| w[0].0 < w[1].0),
        "{seen:?}"
    );
    assert_eq!(seen.last().map(|&(d, t)| d == t), Some(true), "{seen:?}");
}

#[test]
fn the_index_reports_monotone_progress_and_is_the_same_bytes() {
    let d = folder("pace_idx");
    let src = d.join("a.mzML");
    std::fs::write(&src, crate::tests::mzml(1.0)).unwrap();
    let (a, b) = (d.join("a.mzidx"), d.join("b.mzidx"));
    let budget = mzlab_core::mzidx::DEFAULT_BUDGET;
    crate::build_index_of(&src, "", &a, budget).unwrap();
    let mut seen = Vec::new();
    let step = &mut |d, t| seen.push((d, t));
    crate::flow_pace::build_index_with(&src, "", &b, budget, step, &None).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    well_formed(&seen);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_conversion_reports_monotone_progress_and_is_the_same_bytes() {
    let d = folder("pace_conv");
    let src = makers(&d, false).join("a.mzXML");
    let (a, b) = (d.join("a.mzML"), d.join("b.mzML"));
    crate::flow_base::write_mzml(&src, None, &a, Peaks::File, Options::default()).unwrap();
    let mut seen = Vec::new();
    let step = &mut |d, t| seen.push((d, t));
    let how = (Peaks::File, Options::default(), SpectrumType::Auto);
    crate::flow_base::write_mzml_with(&src, None, &b, how, step, &None).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    well_formed(&seen);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_hash_taken_while_writing_is_the_hash_of_the_file_and_the_memo_of_the_input_changes_no_byte()
{
    let d = folder("pace_hash");
    let src = makers(&d, false).join("a.mzXML");
    let how = (Peaks::File, Options::default(), SpectrumType::Auto);
    // no memo of the input yet: the reader takes the SHA-1 of the header itself
    let a = d.join("a.mzML");
    let (_, bytes, sha, _, _, _) =
        crate::flow_base::write_mzml_with(&src, None, &a, how, &mut |_, _| {}, &None).unwrap();
    assert_eq!(
        crate::flow_hash::file_sha256(&a).unwrap(),
        (bytes, sha.clone())
    );
    assert_eq!(std::fs::metadata(&a).unwrap().len(), bytes);
    // `digest` hashes the input once for both, the reader then takes the SHA-1 from it
    let (len, sha256) = crate::flow_set::digest(&src).unwrap();
    assert_eq!(len, std::fs::metadata(&src).unwrap().len());
    assert_eq!(sha256, crate::flow_hash::file_sha256(&src).unwrap().1);
    let given = crate::flow_set::file_set(&src).unwrap().members[0]
        .sha1
        .clone();
    let mut f = std::fs::File::open(&src).unwrap();
    let size = f.metadata().unwrap().len();
    assert_eq!(
        given,
        Some(mzlab_core::method::sha1_hex(&mut f, size).unwrap())
    );
    let b = d.join("b.mzML");
    crate::flow_base::write_mzml_with(&src, None, &b, how, &mut |_, _| {}, &None).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_tiny_budget_spills_to_a_scratch_file_that_is_removed_and_changes_no_byte() {
    let d = folder("pace_spill");
    let src = d.join("a.mzML");
    std::fs::write(&src, crate::tests::mzml(1.0)).unwrap();
    let (big, small) = (d.join("big.mzidx"), d.join("small.mzidx"));
    crate::build_index_of(&src, "", &big, 1 << 30).unwrap();
    crate::build_index_of(&src, "", &small, 1 << 10).unwrap();
    assert_eq!(std::fs::read(&big).unwrap(), std::fs::read(&small).unwrap());
    let mut names: Vec<_> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["a.mzML", "big.mzidx", "small.mzidx"],
        "no scratch is left"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// A file read through the registry (mzXML, ANDI) has its fingerprints taken by a second thread while its scans are decoded: the index is the same
/// bytes as with the fingerprints taken first (`upload::impronte`), and a job cancelled before it starts ends with `err.flow.cancelled`.
#[test]
fn the_fingerprints_taken_beside_the_scans_change_no_byte_and_a_cancel_stops() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    let d = folder("pace_prints");
    let src = makers(&d, false);
    let budget = mzlab_core::mzidx::DEFAULT_BUDGET;
    for f in ["a.mzXML", "b.cdf"] {
        let p = src.join(f);
        let a = d.join(format!("{f}.mzidx"));
        crate::build_index_of(&p, "", &a, budget).unwrap();
        let mut fs = crate::flow_set::file_set(&p).unwrap();
        let imp = mzlab_core::upload::impronte(&mut fs).unwrap();
        let mut l = mzlab_lettori::open(fs, &mzlab_core::readers::Limits::desktop()).unwrap();
        let mut out = std::io::Cursor::new(Vec::new());
        mzlab_core::upload::index_reader_with(
            &mut *l,
            0,
            &mut || Ok(imp.clone()),
            f,
            &mut out,
            budget,
            None,
            None,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), out.into_inner(), "{f}");
        let stop = Some(Arc::new(AtomicBool::new(true)));
        let e = crate::flow_pace::build_index_with(
            &p,
            "",
            &d.join("x.mzidx"),
            budget,
            &mut |_, _| {},
            &stop,
        )
        .unwrap_err();
        assert_eq!(e.key, "err.flow.cancelled", "{f}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_dataset_hashed_before_its_index_is_not_read_again_for_its_prints_and_gives_the_same_bytes() {
    let d = folder("pace_digest");
    if !wiff(&d, "w", 2) {
        return;
    }
    let src = d.join("w.wiff");
    let (a, b) = (d.join("a.mzidx"), d.join("b.mzidx"));
    let budget = mzlab_core::mzidx::DEFAULT_BUDGET;
    // not hashed yet: the fingerprints come from a read of their own
    assert!(crate::flow_set::known_prints(&src).unwrap().is_none());
    crate::build_index_of(&src, "w.wiff@2", &a, budget).unwrap();
    crate::flow_set::digest(&src).unwrap();
    let mut fs = crate::flow_set::file_set(&src).unwrap();
    let read = mzlab_core::upload::impronte(&mut fs).unwrap();
    assert_eq!(read.len(), 2);
    assert_eq!(crate::flow_set::known_prints(&src).unwrap(), Some(read));
    crate::build_index_of(&src, "w.wiff@2", &b, budget).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    // hashed without the SHA-1 (a plan that converts nothing): the prints are known, their SHA-1 empty, and the index the same bytes
    assert!(wiff(&d, "v", 2));
    let (src2, c, e) = (d.join("v.wiff"), d.join("c.mzidx"), d.join("e.mzidx"));
    crate::build_index_of(&src2, "v.wiff@2", &c, budget).unwrap();
    crate::flow_set::digest_for(&src2, false).unwrap();
    let prints = crate::flow_set::known_prints(&src2).unwrap().unwrap();
    assert!(prints.iter().all(|m| m.sha1.is_empty()));
    crate::build_index_of(&src2, "v.wiff@2", &e, budget).unwrap();
    assert_eq!(std::fs::read(&c).unwrap(), std::fs::read(&e).unwrap());
    // a member that changed since `digest` (another size) is read again, never taken from the stale hash
    let scan = d.join("w.wiff.scan");
    let mut bytes = std::fs::read(&scan).unwrap();
    bytes.push(0);
    std::fs::write(&scan, bytes).unwrap();
    assert!(crate::flow_set::known_prints(&src).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mzml_index_and_run_agree_on_the_cause_of_missing_spectra() {
    let dir = folder("pace_loss");
    let xml = String::from_utf8(crate::tests::mzml(1.0))
        .unwrap()
        .replace("spectrumList count=\"120\"", "spectrumList count=\"121\"");
    let (cut, _) = xml.split_once("</mzML>").unwrap();
    for (name, data, cause) in [
        ("closed.mzML", xml.as_str(), mzlab_core::mzml::FEWER),
        ("cut.mzML", cut, mzlab_core::readers::TRUNCATED),
    ] {
        let path = dir.join(name);
        let idx = path.with_extension("mzidx");
        std::fs::write(&path, data).unwrap();
        for known in [false, true] {
            if known {
                crate::flow_set::digest(&path).unwrap();
            }
            let losses = crate::flow_pace::build_index_with(
                &path,
                "",
                &idx,
                mzlab_core::mzidx::DEFAULT_BUDGET,
                &mut |_, _| {},
                &None,
            )
            .unwrap();
            assert_eq!(losses, mzlab_core::readers::Losses::of(121, 120, cause));
            let index = crate::flow_base::open(&idx).unwrap();
            let lost = index.source.get("lost").unwrap();
            for key in ["declared", "read", "cause"] {
                assert_eq!(lost.get(key), losses.note().get(key));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_mzml_that_grows_while_it_is_indexed_is_said_to_be_still_written() {
    let dir = folder("pace_grow");
    let xml = String::from_utf8(crate::tests::mzml(1.0)).unwrap();
    let at = |k: usize| xml.match_indices("<spectrum ").nth(k).unwrap().0;
    let (path, idx) = (dir.join("live.mzML"), dir.join("live.mzidx"));
    let budget = mzlab_core::mzidx::DEFAULT_BUDGET;
    let build = |step: &mut dyn FnMut(usize, usize)| {
        crate::flow_pace::build_index_with(&path, "", &idx, budget, step, &None)
    };
    std::fs::write(&path, &xml[..at(40)]).unwrap();
    // the writer adds spectra after the scan table was made: more spectra than counted
    let error = build(&mut |_, _| std::fs::write(&path, &xml[..at(80)]).unwrap()).unwrap_err();
    assert_eq!(error.key, "err.file.wiffGrowing", "{error}");
    let said = error.to_string();
    assert!(said.contains("live.mzML"), "{said}");
    assert!(said.contains(&at(80).to_string()), "{said}");
    // nobody writes it any more: the cut file opens with what it holds
    assert_eq!(build(&mut |_, _| {}).unwrap().read, 80);
    let _ = std::fs::remove_dir_all(&dir);
}
