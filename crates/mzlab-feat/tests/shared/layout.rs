//! Shared: groups of the given sizes, the first as reference.

use mzlab_feat::stat::Layout;

pub fn layout(sizes: &[usize]) -> Layout {
    let group_of: Vec<Option<usize>> = sizes
        .iter()
        .enumerate()
        .flat_map(|(g, &n)| std::iter::repeat_n(Some(g), n))
        .collect();
    Layout {
        names: (0..sizes.len()).map(|g| format!("g{g}")).collect(),
        blank: vec![false; group_of.len()],
        group_of,
        reference: Some(0),
        left_out: Vec::new(),
    }
}
