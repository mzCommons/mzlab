//! A product that elutes with a constant contaminant keeps its own row: a link that one file guesses by co-elution is not enough when another file shows
//! one ion without the other. Invented ions.

use mzlab_feat::famalign::{align_families, FamAlignParams};
use mzlab_feat::table::{
    Aligned, FileFeatures, FLAG_GOOD, ROLE_ADDUCT, ROLE_ISF, ROLE_M, ROLE_UNDETERMINED,
};

const CONTAMINANT: f64 = 310.2000;
const PRODUCT: f64 = 262.1000;
/// The weakest ion of every file: it says what a file can still see.
const WEAK: f64 = 150.0500;

/// A file with the constant contaminant and `product` (height, role); a role other than M puts it in the family of the contaminant.
fn file(product: Option<(f32, u8)>) -> FileFeatures {
    let mut ions = vec![(WEAK, 9.0f32, 1e2f32, ROLE_M)];
    ions.extend(product.map(|(h, role)| (PRODUCT, 5.0, h, role)));
    ions.push((CONTAMINANT, 5.0, 1e6, ROLE_M));
    let root = ions.len() as u32;
    let mut f = FileFeatures::default();
    for (i, (mz, rt, height, role)) in ions.into_iter().enumerate() {
        f.mz.push(mz);
        f.rt.push(rt);
        f.left.push(rt - 0.05);
        f.right.push(rt + 0.05);
        f.area.push(f64::from(height) * 40.0);
        f.height.push(height);
        f.flags.push(FLAG_GOOD);
        f.role.push(role);
        f.charge.push(1);
        f.family_id
            .push(if role == ROLE_M { i as u32 + 1 } else { root });
    }
    f
}

fn table(files: &[FileFeatures]) -> Aligned {
    let refs: Vec<&FileFeatures> = files.iter().collect();
    align_families(&refs, &FamAlignParams::default()).unwrap()
}

fn apart(al: &Aligned) -> bool {
    let (a, b) = (al.rows_near(CONTAMINANT, 5.0), al.rows_near(PRODUCT, 5.0));
    assert!(!a.is_empty() && !b.is_empty());
    a.iter().all(|r| !b.contains(r))
}

/// The series: a start without the product, then the product in three files, with `role` in the last two.
fn product_with(role: u8, start: Option<(f32, u8)>) -> Aligned {
    table(&[
        file(start),
        file(Some((2e5, ROLE_M))),
        file(Some((3e5, role))),
        file(Some((4e5, role))),
    ])
}

#[test]
fn a_product_absent_from_the_start_leaves_the_row_of_the_contaminant() {
    let al = product_with(ROLE_UNDETERMINED, None);
    assert!(apart(&al));
    let r = al.rows_near(PRODUCT, 5.0)[0];
    let areas: Vec<f64> = (0..4).map(|k| al.area[al.cell(r, k)]).collect();
    assert_eq!(areas, [0.0, 8e6, 12e6, 16e6], "its own areas");
}

#[test]
fn a_proved_adduct_or_an_ion_seen_in_every_file_stays_in_the_family() {
    assert!(!apart(&product_with(ROLE_ADDUCT, None)));
    assert!(!apart(&product_with(
        ROLE_UNDETERMINED,
        Some((2e5, ROLE_M))
    )));
}

/// Too weak to be seen where it is missing: its absence says nothing.
#[test]
fn an_absence_under_the_weakest_peaks_does_not_split_a_family() {
    let files = [
        file(None),
        file(Some((2e2, ROLE_M))),
        file(Some((2e2, ROLE_UNDETERMINED))),
    ];
    assert!(!apart(&table(&files)));
}

/// The product gives the constant ion as an in-source fragment in one file. The ion is also there before the product forms, so both keep a row; with a
/// product in every file nothing says that the fragment is a compound of its own.
#[test]
fn a_fragment_that_is_there_without_its_parent_is_a_compound_of_its_own() {
    let proved = |start| {
        let mut last = file(Some((4e5, ROLE_M)));
        let (product, fragment) = (1, 2);
        last.role[fragment] = ROLE_ISF;
        last.family_id[fragment] = product as u32 + 1;
        table(&[file(start), file(Some((3e5, ROLE_M))), last])
    };
    let al = proved(None);
    assert!(apart(&al));
    let r = al.rows_near(PRODUCT, 5.0)[0];
    assert_eq!(al.area[al.cell(r, 2)], 16e6, "its own area");
    assert!(!apart(&proved(Some((2e5, ROLE_M)))));
}
