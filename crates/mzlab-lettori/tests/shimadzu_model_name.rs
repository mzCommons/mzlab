#![cfg(feature = "shimadzu")]
//! The name of an older Shimadzu triple quadrupole, on a container built here.
mod common;

use common::shimadzu::lcd_tlm_more;
use mzlab_core::readers::{FileSet, Limits, Member};

/// A triple-quadrupole `.lcd` with the configuration of an LCMS-8040: the family in `GUM.CONFIG`, `port` as the name of what is on the USB port.
fn lcd_tlm_named(port: &str) -> Vec<u8> {
    let wide = |t: &str| {
        t.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<u8>>()
    };
    let system = format!(
        "<IN>LCMS-8000-lab</IN>&lt;USBSN&gt;1&lt;/USBSN&gt;&lt;USBPN&gt;{port}&lt;/USBPN&gt;"
    );
    lcd_tlm_more(
        2,
        &[
            (
                "GUMM_Information/ShimadzuLCMS3030.1/GUM.CONFIG",
                wide("<SN>LCMS-3030</SN>"),
            ),
            (
                "GUMM_Information/GUMMSubStg/SystemInformation",
                wide(&system),
            ),
        ],
    )
}

#[test]
fn an_older_triple_quadrupole_takes_its_name_from_the_usb_port() {
    for (port, name) in [("LCMS-8040", "LCMS-8040"), ("CBM-20A", "Shimadzu")] {
        let b = lcd_tlm_named(port);
        let one = Member {
            name: "q.lcd".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        };
        let set = FileSet { members: vec![one] };
        let mut l = mzlab_lettori::open_bare(set, &Limits::sito()).unwrap();
        let x = String::from_utf8(common::written_mzml(&mut l)).unwrap();
        assert!(x.contains(&format!("value=\"{name}\"")), "{port}: {name}");
    }
}
