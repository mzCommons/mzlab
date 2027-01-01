use super::*;

fn ask(text: &str) -> Union {
    Union::of(&Query::parse(text)).unwrap()
}

#[test]
fn a_group_in_two_files_is_one_product_and_the_control_is_joined_the_same_way() {
    let u = ask("op=union&parent=364.0737&files=3&real=0:305.0699:8.8:-9.1,1:305.0701:9.0:-8,2:211.1:3.0:-7,0:211.1:3.2:-12&ctl=0:0:400.1:5.0,0:1:400.1:5.1,4:2:300.2:6.0,4:0:300.2:6.05,9:1:250.5:2.0");
    let out = union_of(&u);
    assert_eq!(out.summary, "{\"n_groups\":2,\"n_in_files\":2}");
    // the product in files 0 and 1 and the one in 0 and 2 (the best chance of each is its key)
    assert_eq!(out.rows.len(), 2);
    assert!(
        out.rows[0].contains("\"n_files\":2") && out.rows[1].contains("\"n_files\":2"),
        "{:?}",
        out.rows
    );
    // the surest first
    assert!(
        out.rows[0].contains("\"files\":[0,2]") && out.rows[0].contains("\"log10_p\":-12"),
        "{:?}",
        out.rows
    );
    assert!(
        out.rows[1].contains("\"files\":[0,1]")
            && out.rows[1].contains("\"precursor_mz\":305.0699"),
        "{:?}",
        out.rows
    );
    assert!(out.rows[1].contains("\"delta\":-59.0038"), "{:?}", out.rows);
    // the moved sets: two of them put a group in two files, one puts a group in one file
    assert!(
        out.members
            .contains("\"in_files\":[1,0,0,0,1,0,0,0,0,0,0,0,0,0,0]"),
        "{}",
        out.members
    );
    assert!(
        out.members
            .contains("\"groups_found\":[1,0,0,0,1,0,0,0,0,1,0,0,0,0,0]"),
        "{}",
        out.members
    );
    assert!(
        out.members.contains("\"mean\":0.13,\"max\":1"),
        "{}",
        out.members
    );
}

#[test]
fn a_group_too_far_in_time_or_mass_is_not_the_same_product() {
    let u = ask("op=union&parent=364.0737&files=2&real=0:305.0699:8.8:-9,1:305.0701:9.5:-9,0:211.1:3.0:-7,1:211.15:3.1:-7");
    let out = union_of(&u);
    assert_eq!(out.summary, "{\"n_groups\":4,\"n_in_files\":0}");
}

#[test]
fn a_question_that_is_not_well_formed_is_refused() {
    for q in [
        "op=union&files=2",
        "op=union&parent=364&files=0",
        "op=union&parent=364&files=2&real=0:305:8",
        "op=union&parent=364&files=2&real=2:305:8:-9",
        "op=union&parent=364&files=2&ctl=15:0:305:8",
    ] {
        assert!(Union::of(&Query::parse(q)).is_err(), "{q}");
    }
}

#[test]
fn the_key_of_a_product_does_not_depend_on_the_order_of_the_files() {
    // the same chance and time in two files, a precursor a little different in each (within 5 ppm)
    let a = "op=union&parent=364.0737&files=2&real=0:305.0699:8.8:-9,1:305.0700:8.8:-9,0:211.1:3.0:-7,1:211.1:3.0:-7";
    let b = "op=union&parent=364.0737&files=2&real=1:305.0700:8.8:-9,0:305.0699:8.8:-9,1:211.1:3.0:-7,0:211.1:3.0:-7";
    let (x, y) = (union_of(&ask(a)), union_of(&ask(b)));
    assert_eq!(x.rows, y.rows);
    // the lower precursor of the two keys whatever the order, the surest chance first
    assert!(
        x.rows[0].contains("\"precursor_mz\":305.0699")
            && x.rows[1].contains("\"precursor_mz\":211.1"),
        "{:?}",
        x.rows
    );
    // the control joined the same way
    let c = "op=union&parent=364.0737&files=2&ctl=0:0:400.1:5.0,0:1:400.1001:5.0";
    let d = "op=union&parent=364.0737&files=2&ctl=0:1:400.1001:5.0,0:0:400.1:5.0";
    assert_eq!(union_of(&ask(c)).members, union_of(&ask(d)).members);
}
