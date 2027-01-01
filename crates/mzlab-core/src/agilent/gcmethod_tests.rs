use super::layouts::translated;
use super::*;

const STEPS: &str = "Injection Location:  Rear
GC
Oven
Equilibration Time                           1 min
Oven Program                                 On
    50 °C for 2 min
    then 12 °C/min to 180 °C for 3 min
Oven#2                                           then 5 °C/min to 220 °C for 4 min
Run Time                                     30 min
Front SS Inlet He
Mode                                         Split
Heater                                       On    210 °C
Back SS Inlet He
Mode                                         Splitless
Heater                                       On    240 °C
Pressure                                     Off    3 psi
Back Aux Heater
Temperature Program                          On
    275 degrees C for 99 min
Thermal Aux 2 {MSD Transfer Line}
Temperature Program                          On
    260 °C for 0 min
Column #1
Maker  Phase One
300 °C: 20 m x 180 µm x 0.18 µm
In: Back SS Inlet He
(Initial)                                    50 °C
Flow                                         0.8 mL/min
Column #2
Other phase
Flow                                         2 mL/min
MS Information
(Initial)                                    999 °C
";

#[test]
fn steps_in_words_the_inlet_of_the_injection_and_its_column() {
    let g = parse_gc(STEPS);
    let doc = section(&g).unwrap().json();
    let oven = "\"oven\":{\"initial_C\":50,\"initial_hold_min\":2,\"ramps\":[{\"rate_C_min\":12,\"to_C\":180,\"hold_min\":3},{\"rate_C_min\":5,\"to_C\":220,\"hold_min\":4}],\"equilibration_min\":1},\"run_time_min\":30";
    assert!(doc.contains(oven), "{doc}");
    let inlet = "\"inlet\":{\"name\":\"Back SS Inlet He\",\"mode\":\"Splitless\",\"heater_C\":240}";
    assert!(doc.contains(inlet), "{doc}");
    let column = "\"column\":{\"name\":\"Maker Phase One\",\"length_m\":20,\"inner_diameter_um\":180,\"film_um\":0.18,\"flow_mL_min\":0.8}";
    assert!(doc.contains(column), "{doc}");
    assert!(doc.contains("\"transfer_line_C\":260"), "{doc}");
}

#[test]
fn numbered_rates_and_the_table_of_a_6890() {
    let numbered = "Oven\nTemperature\n(Initial)                                    60 °C\nHold Time                                    1 min\nProgram\n#1 Rate                                      15 °C/min\n#1 Value                                     240 °C\n#1 Hold Time                                 2 min\nColumn\nColumn #1\nFlow\n(Initial)                                    1.2 mL/min\nColumn Information                           Maker 1-2\nPhase\nDimensions                                   30 m x 250 µm x 0.25 µm\nIn                                           Front SS Inlet He\n";
    let g = parse_gc(numbered);
    let ramp = OvenRamp {
        rate_c_min: 15.0,
        to_c: 240.0,
        hold_min: 2.0,
    };
    assert_eq!((g.oven_initial_c, g.oven_ramps), (Some(60.0), vec![ramp]));
    assert_eq!(
        (g.column_name.as_str(), g.column_flow_ml_min),
        ("Phase", Some(1.2))
    );
    let table = "OVEN\n   Initial temp:  70 'C (On)              Maximum temp:  300 'C\n   Initial time:  3.00 min                 Equilibration time:  0.50 min\n   Ramps:\n      #  Rate  Final temp  Final time\n      1 10.00      190        1.00\n      2   0.0(Off)\n   Run time:  16.00 min\nFRONT INLET (SPLIT/SPLITLESS)\n   Mode:  Split\n";
    let doc = section(&parse_gc(table)).unwrap().json();
    assert_eq!(doc, "{\"oven\":{\"initial_C\":70,\"initial_hold_min\":3,\"ramps\":[{\"rate_C_min\":10,\"to_C\":190,\"hold_min\":1}],\"equilibration_min\":0.5},\"run_time_min\":16,\"inlet\":{\"name\":\"Front Inlet\",\"mode\":\"Split\"}}");
    assert!(section(&parse_gc("Sample Inlet : GC\n")).is_none());
    let old = "Front Inlet Title                            SPLIT/SPLITLESS\nOven\nOven Program On\n    80 \u{fffd} for 1 min\nColumn #1\nMaker\nphase\nHeater                                       Oven\n";
    let g = parse_gc(old);
    assert_eq!((g.inlet.as_str(), g.oven_initial_c), ("", Some(80.0)));
    assert_eq!(g.column_name, "Maker phase");
}

#[test]
fn without_an_injection_location_the_injector_says_which_inlet() {
    let text = "Front Injector\nSyringe Size                                 10 µL\nBack SS Inlet He\nMode                                         Split\nFront SS Inlet He\nMode                                         Splitless\n";
    assert_eq!(parse_gc(text).inlet, "Front SS Inlet He");
    let both = format!("Back Injector\n{text}");
    assert_eq!(parse_gc(&both).inlet, "");
}

/// Two inlets and two columns side by side; the injection location is the sampler, so the installed column says which inlet counts.
const SIDE_BY_SIDE: &str = "Injection Location : ALS
OVEN
   Initial temp:  70 'C (On)               Maximum temp:  300 'C
   Initial time:  3.00 min                 Equilibration time:  0.50 min
   Run time:  16.00 min

FRONT INLET (SPLIT/SPLITLESS)           BACK INLET (SPLIT/SPLITLESS)
   Mode:  Split                            Mode:  Splitless
   Initial temp:  60 'C (Off)              Initial temp:  230 'C (On)
   Pressure:  0.00 psi (Off)               Pressure:  9.50 psi (On)
   Total flow:  45.0 mL/min                Split ratio:  3:1
                                           Total flow:  8.0 mL/min

COLUMN 1                                COLUMN 2
   Capillary Column                        (not installed)
   Model Number:  Maker 12-3
   PH-1
   Max temperature:  320 'C
   Nominal length:  20.0 m
   Nominal diameter:  180.00 um
   Nominal film thickness:  0.18 um
   Mode:  constant flow
   Initial flow:  0.9 mL/min
   Average velocity:  33 cm/sec
   Inlet:  Back Inlet

THERMAL AUX 2
   Use:  MSD Transfer Line Heater
   Initial temp:  270 'C (On)

                               GC Injector
     Back Injector:
        Injection Volume           3.00 microliters
";

#[test]
fn the_side_by_side_blocks_of_a_6890() {
    let doc = section(&parse_gc(SIDE_BY_SIDE)).unwrap().json();
    let inlet = "\"inlet\":{\"name\":\"Back Inlet\",\"mode\":\"Splitless\",\"heater_C\":230,\"pressure_psi\":9.5,\"total_flow_mL_min\":8}";
    assert!(doc.contains(inlet), "{doc}");
    let column = "\"column\":{\"name\":\"PH-1\",\"description\":\"Maker 12-3\",\"length_m\":20,\"inner_diameter_um\":180,\"film_um\":0.18,\"flow_mL_min\":0.9,\"control_mode\":\"constant flow\"}";
    assert!(doc.contains(column), "{doc}");
    assert!(
        doc.ends_with("\"transfer_line_C\":270,\"injection_uL\":3}"),
        "{doc}"
    );
}

const KEYED: &str = "Injection Location:  Front
GC
OVEN
Initial conditions
Oven Equilibration Time                      0.7
Initial Oven Temperature                     60
Initial Oven Time                            2
Ramps
#1 Rate                                      15
#1 Value                                     210
#1 Hold Time                                 1

FRONT INLET
Front Inlet Title                            SPLIT/SPLITLESS
Split/Splitless Front Inlet Injection Mode   Split
Split/Splitless Front Inlet Temperature      230
Front Inlet Zone Control                     On
Split/Splitless Front Inlet Pressure         7.5 psi
Front Inlet Pressure Control                 On
Split/Splitless Front Inlet Total Flow       52.0 mL/min

BACK INLET
Back Inlet Title                             SPLIT/SPLITLESS
Split/Splitless Back Inlet Temperature       50
Back Inlet Zone Control                      Off

COLUMN 1
Column 1 Manufacturer                        Maker
Column 1 Type                                12-3
Column 1 Description                         PH-1, 0.18mm * 20m * 0.18um
Column 1 Length                              20
Column 1 Diameter                            180
Column 1 Film Thickness                      0.18
Column 1 Source                              Front Inlet
Column 1 Mode                                Constant flow
Column 1 Flow                                0.9 mL/min

THERMAL AUX 2
Thermal Aux 2 Heater Type                    MSD
Thermal Aux 2 Heater Initial Temperature     270
Thermal Aux 2 Heater                         On
";

#[test]
fn one_key_for_each_setting() {
    let doc = section(&parse_gc(KEYED)).unwrap().json();
    let oven = "\"oven\":{\"initial_C\":60,\"initial_hold_min\":2,\"ramps\":[{\"rate_C_min\":15,\"to_C\":210,\"hold_min\":1}],\"equilibration_min\":0.7}";
    assert!(doc.contains(oven), "{doc}");
    let inlet = "\"inlet\":{\"name\":\"Front Inlet\",\"mode\":\"Split\",\"heater_C\":230,\"pressure_psi\":7.5,\"total_flow_mL_min\":52}";
    assert!(doc.contains(inlet), "{doc}");
    let column = "\"column\":{\"name\":\"PH-1, 0.18mm * 20m * 0.18um\",\"description\":\"Maker 12-3\",\"length_m\":20,\"inner_diameter_um\":180,\"film_um\":0.18,\"flow_mL_min\":0.9,\"control_mode\":\"Constant flow\"}";
    assert!(doc.contains(column), "{doc}");
    assert!(doc.contains("\"transfer_line_C\":270"), "{doc}");
}

/// A ChemStation report in Chinese, as its GBK bytes (values invented).
const CHINESE: &[&[u8]] = &[
    b"\xd1\xf9\xc6\xb7\xbd\xf8\xd1\xf9\xbf\xda\xa3\xbaGC",
    b"\xd6\xf9\xcf\xe4",
    b"\xc6\xbd\xba\xe2\xca\xb1\xbc\xe4                                     0.7 \xb7\xd6\xd6\xd3",
    b"\xd6\xf9\xcf\xe4 \xb3\xcc\xd0\xf2                                    \xb4\xf2\xbf\xaa",
    b"    60 \xa1\xe3C \xd3\xc3\xd3\xda 2 \xb7\xd6\xd6\xd3",
    b"#1    \xc8\xbb\xba\xf3 15 \xa1\xe3C/min \xb5\xbd 210 \xa1\xe3C \xd3\xc3\xd3\xda 1 \xb7\xd6\xd6\xd3",
    b"\xd4\xcb\xd0\xd0\xca\xb1\xbc\xe4                                     13 \xb7\xd6\xd6\xd3",
    b"\xc7\xb0\xbd\xf8\xd1\xf9\xc6\xf7",
    b"\xbd\xf8\xd1\xf9\xc1\xbf                                       3 \xa6\xccL",
    b"\xc7\xb0 SS \xbd\xf8\xd1\xf9\xbf\xda He",
    b"\xc4\xa3\xca\xbd                                         \xb2\xbb\xb7\xd6\xc1\xf7",
    b"\xbc\xd3\xc8\xc8\xc6\xf7                                       \xb4\xf2\xbf\xaa    230 \xa1\xe3C",
    b"\xd1\xb9\xc1\xa6                                         \xb4\xf2\xbf\xaa    7.5 psi",
    b"\xd7\xdc\xc1\xf7\xcb\xd9                                       \xb4\xf2\xbf\xaa    52 mL/min",
    b"\xb8\xa8\xd6\xfa\xbc\xd3\xc8\xc8\xc7\xf8 2 (MSD \xb4\xab\xca\xe4\xcf\xdf)",
    b"\xbc\xd3\xc8\xc8\xc6\xf7                                       \xb4\xf2\xbf\xaa",
    b"\xce\xc2\xb6\xc8 \xb3\xcc\xd0\xf2                                    \xb4\xf2\xbf\xaa",
    b"    270 \xa1\xe3C \xd3\xc3\xd3\xda 0 \xb7\xd6\xd6\xd3",
    b"\xc9\xab\xc6\xd7\xd6\xf9 #1",
    b"Maker 12-3: 111.22222",
    b"Phase one",
    b"325 \xa1\xe3C: 20 m x 180 \xa6\xccm x 0.18 \xa6\xccm",
    b"\xbd\xf8\xd1\xf9: \xc7\xb0 SS \xbd\xf8\xd1\xf9\xbf\xda He",
    b"\xb3\xf6\xd1\xf9: \xd5\xe6\xbf\xd5",
    b"\xa3\xa8\xb3\xf5\xca\xbc\xd6\xb5\xa3\xa9                                     60 \xa1\xe3C",
    b"\xc1\xf7\xcb\xd9                                         0.9 mL/min",
    b"\xc6\xbd\xbe\xf9\xcb\xd9\xc2\xca                                     33 cm/sec",
    b"\xc7\xb0\xbc\xec\xb2\xe2\xc6\xf7 NPD",
    b"\xc1\xf7\xcb\xd9                                         5 mL/min",
    b"                                MS \xb2\xc9\xbc\xaf\xb2\xce\xca\xfd",
    b"\xd4\xcb\xd0\xd0\xca\xb1\xbc\xe4                                     99 \xb7\xd6\xd6\xd3",
];

#[test]
fn a_report_in_chinese_gives_the_same_section() {
    let bytes = CHINESE.join(&b'\n');
    let text = String::from_utf8_lossy(&bytes);
    let g = parse_gc_bytes(&bytes, &text);
    let doc = section(&g).unwrap().json();
    let expected = "{\"oven\":{\"initial_C\":60,\"initial_hold_min\":2,\"ramps\":[{\"rate_C_min\":15,\"to_C\":210,\"hold_min\":1}],\"equilibration_min\":0.7},\"run_time_min\":13,\"inlet\":{\"name\":\"Front SS Inlet He\",\"mode\":\"Splitless\",\"heater_C\":230,\"pressure_psi\":7.5,\"total_flow_mL_min\":52},\"column\":{\"name\":\"Maker 12-3: 111.22222 Phase one\",\"length_m\":20,\"inner_diameter_um\":180,\"film_um\":0.18,\"flow_mL_min\":0.9},\"transfer_line_C\":270,\"injection_uL\":3}";
    assert_eq!(doc, expected);
    assert!(translated(b"Oven\n").is_none());
}
