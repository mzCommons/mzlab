//! How the scans of a maker's file are read, the choices of the page for a sample: its profile scans as centroids, and its m/z as measured, without the lock mass
//! correction the reader applies (`mzlab_core::lock_mass`). Every reader the app opens for a sample goes through `Shape::of`.

use mzlab_core::readers::Reader;
use mzlab_core::readers_centroids::centroidato;
use mzlab_core::readers_heavy::fitted;
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shape {
    pub centroid: bool,
    pub measured: bool,
}

impl Shape {
    pub(crate) fn of(self, l: Box<dyn Reader>) -> Box<dyn Reader> {
        // a run whose profile index would fill the disk gives centroids by itself
        let l = self.whole(l);
        if self.centroid {
            l
        } else {
            fitted(l)
        }
    }

    /// `of` for an export: the profile stays, whatever its size, unless the page asked for centroids.
    pub(crate) fn whole(self, mut l: Box<dyn Reader>) -> Box<dyn Reader> {
        if self.measured {
            // a sample that cannot be read says why when it is: the choice holds for the whole reader before the answer
            let _ = l.leave_lock_mass(0);
        }
        if self.centroid {
            centroidato(l)
        } else {
            l
        }
    }

    pub(crate) fn from_json(v: &Value) -> Shape {
        let is = |k: &str| v[k].as_bool().unwrap_or(false);
        Shape {
            centroid: is("centroid"),
            measured: is("measured"),
        }
    }

    /// What tells apart what was made with another choice; as it was before `measured` where that is not asked.
    pub(crate) fn sign(self) -> String {
        let measured = if self.measured { " measured" } else { "" };
        format!("{}{measured}", self.centroid)
    }
}
