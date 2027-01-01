use super::*;

#[test]
fn unescape_entities() {
    assert_eq!(
        unescape("a &lt;b&gt; &amp;&#228;&#xE4; &bogus; &"),
        "a <b> &ää &bogus; &"
    );
}

#[test]
fn the_two_documents_become_rows() {
    let rc = "<DSRdlReport><Section><ModuleDisplayName>Binary Pump</ModuleDisplayName><DeviceType>Binary Pump</DeviceType><ParentSectionName>Stop Time</ParentSectionName><ParameterName>Stoptime</ParameterName><ParameterValue>10.00</ParameterValue><ParameterUnit>min</ParameterUnit></Section></DSRdlReport>";
    let ms = "<NewDataSet><SectionInfo><SectionType>Repeater</SectionType><Name>Time Segment 1</Name></SectionInfo><SectionInfo><SectionType>Table</SectionType><Name>Scan Segments</Name></SectionInfo><SectionInfo><SectionType>Column</SectionType><Name>Prec Ion</Name><RowIndex>0</RowIndex><ColumnIndex>0</ColumnIndex><Value>399.1</Value></SectionInfo><SectionInfo><SectionType>Column</SectionType><Name>Prod Ion</Name><RowIndex>1</RowIndex><ColumnIndex>1</ColumnIndex><Value>250.2</Value></SectionInfo><SectionInfo><SectionType>Parameter</SectionType><Name>Ion Source</Name><Value>ESI</Value></SectionInfo></NewDataSet>";
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let text = format!(
        "<DataFileMethodReport><MethodReport><MethodName>a.m</MethodName><RCDevicesXml>{}</RCDevicesXml><SCICDevicesXml>{}</SCICDevicesXml></MethodReport></DataFileMethodReport>",
        esc(rc),
        esc(ms)
    );
    let m = LcMethod::parse(&text).unwrap();
    assert_eq!(m.name.as_deref(), Some("a.m"));
    assert_eq!(m.rc[0].name, "Stoptime");
    assert_eq!(m.rc[0].section, "Stop Time");
    let t = m.table("Scan Segments", Some(1)).unwrap();
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.cell(0, "Prec Ion"), Some("399.1"));
    assert_eq!(t.cell(1, "Prod Ion"), Some("250.2"));
    assert_eq!(t.cell(0, "Prod Ion"), None);
    assert_eq!(m.param("Ion Source"), Some("ESI"));
    assert!(LcMethod::parse("<x/>").is_none());
}

/// The MS part of a report of two time segments as MassHunter lays it out: both headers first, then the tables of each, found by their repeaters.
fn two_segments(second_start: &str) -> LcMethod {
    let section = |kind: &str, name: &str, at: &str, rest: &str| {
        format!("<SectionInfo><RepeaterId1>QQQ_1</RepeaterId1>{at}<SectionType>{kind}</SectionType><Name>{name}</Name>{rest}</SectionInfo>")
    };
    let cell = |name: &str, row: usize, col: usize, v: &str| {
        let at =
            format!("<RowIndex>{row}</RowIndex><ColumnIndex>{col}</ColumnIndex><Value>{v}</Value>");
        section("Column", name, "", &at)
    };
    let seg = |k: u32| format!("<RepeaterId2>QQQ_1_TimeSegment_{k}</RepeaterId2>");
    let mut ms = section("Table", "Time Segments", "", "");
    for (row, start) in ["0", second_start].iter().enumerate() {
        ms += &cell("Start Time (min)", row, 0, start);
    }
    for k in 1..=2 {
        ms += &section("Repeater", &format!("Time Segment {k}"), &seg(k), "");
    }
    for (k, q1) in [(1, "301.1"), (2, "302.2")] {
        ms += &section("Table", "Scan Segments", &seg(k), "");
        ms += &cell("Prec Ion", 0, 0, q1);
        ms += &section("Parameter", "Delta EMV", &seg(k), "<Value>200</Value>");
    }
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let text = format!(
        "<DataFileMethodReport><SCICDevicesXml>{}</SCICDevicesXml></DataFileMethodReport>",
        esc(&format!("<NewDataSet>{ms}</NewDataSet>"))
    );
    LcMethod::parse(&text).unwrap()
}

#[test]
fn each_time_segment_keeps_its_own_transitions() {
    let m = two_segments("1.5");
    assert_eq!(m.segments(), [1, 2]);
    for (seg, q1) in [(1, "301.1"), (2, "302.2")] {
        let t = m.table("Scan Segments", Some(seg)).unwrap();
        assert_eq!((t.rows.len(), t.cell(0, "Prec Ion")), (1, Some(q1)));
    }
}

#[test]
fn the_pages_of_a_long_transition_list_are_one_segment() {
    let m = two_segments("0");
    assert_eq!(m.segments(), [1]);
    let t = m.table("Scan Segments", Some(1)).unwrap();
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.cell(1, "Prec Ion"), Some("302.2"));
    assert_eq!(m.ms.iter().filter(|p| p.name == "Delta EMV").count(), 1);
}
