//! The strong features and the weak candidates of one file from one view of it: a file that is centroided is centroided once for both.

use super::*;

/// `analyse_file` and `weak_candidates` of one file, the same results as the two apart.
pub fn analyse_with_weak<R: ReadAt>(
    index: &mut Index<R>,
    r: &Recipe,
) -> Result<(FileFeatures, FileFeatures)> {
    if let Some(mut c) = centroids_of(index, r)? {
        return both(&mut c.index, r);
    }
    both(index, r)
}

fn both<R: ReadAt>(index: &mut Index<R>, r: &Recipe) -> Result<(FileFeatures, FileFeatures)> {
    let strong = analyse_plain(index, r, &mut |_, _| {})?;
    Ok((strong, weak_plain(index, r)?))
}
