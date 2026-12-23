//! Rows of a table by their number, without the walk of the whole tree, and the first columns of every row without the pages a long value overflows to: a table of spectra
//! is listed once and then read one frame at a time.

use super::*;

impl Sqlite {
    /// Gives `f` the number and the first `columns` columns of every row of the tree at `root`, from the part of the record that lies in its page.
    pub fn heads<F>(&mut self, root: u32, columns: usize, mut f: F) -> Result<()>
    where
        F: FnMut(i64, &[Val]) -> Result<()>,
    {
        self.leaves(root, (i64::MIN, i64::MAX), |s, p, at| {
            let (tot, rowid, start) = head(p, at)?;
            let local = p.get(start..start + s.local(tot, false));
            let local = local.ok_or_else(|| broken("cell payload"))?;
            f(rowid, &first(local, columns)?)
        })
    }

    /// Gives `f` the rows of the tree at `root` whose number is in `range`, ends included, in order.
    pub fn rows_in<F>(&mut self, root: u32, range: (i64, i64), mut f: F) -> Result<()>
    where
        F: FnMut(i64, &[Val]) -> Result<()>,
    {
        let (mut q, mut row) = (Vec::new(), Vec::new());
        self.leaves(root, range, |s, p, at| {
            let (_, rowid, _) = head(p, at)?;
            if (range.0..=range.1).contains(&rowid) {
                s.cell(p, at, false, None, &mut q, &mut row)?;
                f(rowid, &row)?;
            }
            Ok(())
        })
    }

    /// Gives `f` every cell of the leaves that may hold a row of `range`: the page and where the cell starts.
    fn leaves<F>(&mut self, root: u32, range: (i64, i64), mut f: F) -> Result<()>
    where
        F: FnMut(&mut Sqlite, &[u8], usize) -> Result<()>,
    {
        let (mut stack, mut seen, mut p) = (vec![(root, 0)], HashSet::new(), Vec::new());
        while let Some((n, depth)) = stack.pop() {
            self.limits.profondita_ok(depth)?;
            if !seen.insert(n) {
                return Err(broken("page cycle"));
            }
            self.page_in(n, &mut p)?;
            let (base, kind, cells, cap) = self.page_header(&p, n)?;
            let page = self.page;
            let cell = |p: &[u8], i: usize| {
                let at = u16_be(p, cap + 2 * i).filter(|&c| c < page);
                at.ok_or_else(|| broken("cell offset"))
            };
            match kind {
                LEAF_TAB => {
                    for i in 0..cells {
                        let at = cell(&p, i)?;
                        f(self, &p, at)?;
                    }
                }
                INT_TAB => {
                    // the rows below a child go up to its key; those after the last key are below the right-most one
                    let mut below = Vec::new();
                    let mut before = i64::MIN;
                    for i in 0..cells {
                        let at = cell(&p, i)?;
                        let child = u32_be(&p, at).ok_or_else(|| broken("cell"))?;
                        let key = p.get(at + 4..).and_then(varint);
                        let key = key.ok_or_else(|| broken("cell"))?.0 as i64;
                        if key >= range.0 && before < range.1 {
                            below.push((child, depth + 1));
                        }
                        before = key;
                    }
                    if before < range.1 {
                        let right = u32_be(&p, base + 8).ok_or_else(|| broken("page"))?;
                        below.push((right, depth + 1));
                    }
                    stack.extend(below.into_iter().rev());
                }
                _ => return Err(broken("page type")),
            }
        }
        Ok(())
    }
}

/// The bytes of the record of a cell, its row and where the record starts.
fn head(p: &[u8], at: usize) -> Result<(u64, i64, usize)> {
    let of = |at: usize| p.get(at..).and_then(varint).ok_or_else(|| broken("cell"));
    let (tot, a) = of(at)?;
    let (rowid, b) = of(at + a)?;
    Ok((tot, rowid as i64, at + a + b))
}

/// The first `n` values of the record that starts with `b`; a long value cut by the end of the page is an error.
fn first(b: &[u8], n: usize) -> Result<Vec<Val>> {
    let short = || broken("record header");
    let (end, mut at) = varint(b).ok_or_else(short)?;
    let end = usize::try_from(end).ok().filter(|&e| e <= b.len());
    let end = end.ok_or_else(short)?;
    let (mut body, mut out) = (end, Vec::with_capacity(n));
    while at < end && out.len() < n {
        let (serial, k) = varint(&b[at..end]).ok_or_else(|| broken("serial type"))?;
        at += k;
        out.push(value(serial, b, &mut body)?);
    }
    Ok(out)
}
