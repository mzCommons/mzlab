//! The `f64` ETKDG 3D force field (upstream `sci-form-ff` `forcefield/etkdg_3d`); its builder has no maths calls and stays upstream.

mod energy;
mod gradient;
mod optimizer;

pub(crate) use energy::{etkdg_3d_energy_f64, planarity_check_energy_f64};
pub(crate) use gradient::etkdg_3d_gradient_f64;
pub(crate) use optimizer::minimize_etkdg_3d_bfgs;
