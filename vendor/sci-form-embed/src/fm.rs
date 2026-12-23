//! Maths with the same bits on every target: the `libm` crate in a native build, std in the `.wasm` (there std is the same libm code).
//! Same rule and same reason as `crates/mzlab-chem/src/fm.rs`. `black_box`: the compiler works out std maths of a constant, here the `ln` of a bond
//! order, with the library of the computer that builds the `.wasm`, and that last bit is not the one of libm.

macro_rules! same_bits {
    ($($name:ident => $std:ident ($($a:ident),+);)+) => {$(
        #[cfg(target_arch = "wasm32")]
        #[inline]
        pub(crate) fn $name($($a: f64),+) -> f64 {
            same_bits!(@std $std $($a),+)
        }
        #[cfg(not(target_arch = "wasm32"))]
        #[inline]
        pub(crate) fn $name($($a: f64),+) -> f64 {
            libm::$name($($a),+)
        }
    )+};
    (@std $std:ident $x:ident) => { std::hint::black_box($x).$std() };
    (@std $std:ident $x:ident, $y:ident) => { std::hint::black_box($x).$std($y) };
}

same_bits! {
    log => ln(x);
    sin => sin(x);
    cos => cos(x);
    acos => acos(x);
    atan2 => atan2(y, x);
    cbrt => cbrt(x);
}
