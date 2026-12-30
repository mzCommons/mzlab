//! The distance bounds matrix (upstream `sci-form-core` `distgeom/bounds`); the smoothing has no maths calls and stays upstream.

mod geometry;
mod matrix;

pub(crate) use matrix::calculate_bounds_matrix_opts;
