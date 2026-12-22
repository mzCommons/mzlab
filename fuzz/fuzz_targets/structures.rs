#![no_main]

#[path = "../ingressi_text.rs"]
#[allow(dead_code)]
mod ingressi_text;

libfuzzer_sys::fuzz_target!(|data: &[u8]| ingressi_text::structures(data));
