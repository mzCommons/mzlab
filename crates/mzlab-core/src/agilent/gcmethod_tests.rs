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
    assert_eq!(doc, "{\"oven\":{\"initial_C\":70,\"initial_hold_min\":3,\"ramps\":[{\"rate_C_min\":10,\"to_C\":190,\"hold_min\":1}],\"equilibration_min\":0.5},\"run_time_min\":16}");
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
