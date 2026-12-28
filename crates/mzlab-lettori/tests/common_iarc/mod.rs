//! A writer of `.iarc` archives with invented numbers (docs/agenti/iarc.md): a sequence of two samples and a pause, the first with N2 and then CO2, the second with CO2 alone.
//! The HDF5 files come from h5py (`tests/hdf5_fixtures.py`).
#![allow(dead_code)]

pub const N2: &[u8] = include_bytes!("../data/hdf5/iarc_n2.h5");
pub const CO2: &[u8] = include_bytes!("../data/hdf5/iarc_co2.h5");
/// The rows of the two tables, one each second.
pub const ROWS: [usize; 2] = [24, 20];

/// (name in the archive, bytes).
pub type Files = Vec<(String, Vec<u8>)>;

const LIST: &str = "AAAAAAAA-0000-4000-8000-000000000001";
const FIRST: &str = "11111111-0000-4000-8000-000000000001";
const SECOND: &str = "11111111-0000-4000-8000-000000000002";
/// Both gases call their first delta by the same identifier, as the program does.
const DELTA: &str = "dddddddd-0000-4000-8000-000000000001";
const AREA: &str = "a043ca0a-ee0c-41c7-a04d-f6a9b79cfc92";

/// A bag of named values with bags inside.
fn bag(values: &[(&str, &str)], inside: &str) -> String {
    let one = |(n, v): &(&str, &str)| {
        format!("<PersistedPropertyBagProperty><Value>{v}</Value><Identifier>{n}</Identifier></PersistedPropertyBagProperty>")
    };
    let values: String = values.iter().map(one).collect();
    format!("<SerialisablePropertyBag><SerialisedChildPropertyBags>{inside}</SerialisedChildPropertyBags><SerialisedPropertyBagProperties>{values}</SerialisedPropertyBagProperties></SerialisablePropertyBag>")
}

/// A document as the program writes it: UTF-8 with a mark under a line that says UTF-16.
fn document(text: &str) -> Vec<u8> {
    format!("\u{feff}<?xml version=\"1.0\" encoding=\"utf-16\"?>\n{text}").into_bytes()
}

fn gas(name: &str, id: &str, ratios: [(&str, &str); 2], delta: (&str, &str), h3: &str) -> String {
    let ratio = |(label, top): (&str, &str)| {
        let v = [
            ("NumeratorBeamChannel", top),
            ("DenominatorBeamChannel", "Beam1"),
            ("Label", label),
        ];
        bag(&v, "")
    };
    let known = [
        ("MeasuredFieldGuid", DELTA),
        ("Label", delta.0),
        ("Scale", delta.1),
    ];
    let inside: String = ratios.into_iter().map(ratio).collect();
    let own = [
        ("Species", name),
        ("DetectionBeamChannel", "Beam1"),
        ("UniqueSettingsGuid", id),
        ("ApplyH3CorrectionFactor", h3),
        ("H3CorrectionFactor", "7.5"),
    ];
    bag(&own, &(inside + &bag(&known, "")))
}

fn peak(gas: &str, values: &[(&str, &str)]) -> String {
    let one = |(id, v): &(&str, &str)| bag(&[("ValueIdentifier", id), ("Value", v)], "");
    let inside: String = values.iter().map(one).collect();
    bag(&[("SpeciesIdentifier", gas)], &inside)
}

pub fn list() -> Vec<u8> {
    let (n2, co2) = (
        "{EEEEEEEE-0000-4000-8000-000000000001}",
        "eeeeeeee-0000-4000-8000-000000000002",
    );
    let gases = gas(
        "N2",
        n2,
        [("29/28", "Beam2"), ("30/28", "Beam3")],
        ("δ15N", "Air"),
        "False",
    ) + &gas(
        "CO2",
        co2,
        [("45/44", "Beam2"), ("46/44", "Beam3")],
        ("δ13C", "VPDB"),
        "True",
    );
    let results = peak(&n2.to_uppercase(), &[(DELTA, "4.5"), (AREA, "0.25")])
        + &peak(
            co2,
            &[
                (DELTA, "-21.5"),
                ("99999999-0000-4000-8000-000000000009", "77"),
            ],
        )
        + &bag(&[("Element", "Nitrogen"), ("Percent", "12.5")], "");
    let task = format!("<SerialisedProcessingTask><GlobalIdentifier>{FIRST}</GlobalIdentifier><PropertyBag><SerialisedChildPropertyBags>{results}</SerialisedChildPropertyBags></PropertyBag></SerialisedProcessingTask>");
    document(&format!("<SerialisedProcessingList><DefinitionUniqueIdentifier>{{{LIST}}}</DefinitionUniqueIdentifier><PropertyBag><SerialisedChildPropertyBags>{gases}</SerialisedChildPropertyBags></PropertyBag><ProcessingTasks>{task}</ProcessingTasks></SerialisedProcessingList>"))
}

/// A sample: its start and its data sets (identifier, type, start and end in seconds of one minute).
fn task(name: &str, start: &str, sets: &[(&str, &str, u32, u32)]) -> Vec<u8> {
    let set = |(id, kind, from, to): &(&str, &str, u32, u32)| {
        format!("<SerialisableDataSet><Id>{id}</Id><AcquireStartDate>{start}:{from:02}.5</AcquireStartDate><AcquireEndDate>{start}:{to:02}.5</AcquireEndDate><TypeIdentifier>{kind}</TypeIdentifier></SerialisableDataSet>")
    };
    let sets: String = sets.iter().map(set).collect();
    let value = |id: &str, v: &str| {
        format!("<SerialisableTaskValue><ParameterIdentifier>{id}</ParameterIdentifier><Value>{v}</Value></SerialisableTaskValue>")
    };
    let values = value("{CCCCCCCC-0000-4000-8000-000000000001}", "0.75")
        + &value("cccccccc-0000-4000-8000-000000000002", "tray one");
    document(&format!("<SerialisedTask><Name>{name}</Name><MethodId>3</MethodId><AcquisitionStartDate>{start}:00</AcquisitionStartDate><CompletionState>Success</CompletionState><ProcessingListTypeIdentifier>{LIST}</ProcessingListTypeIdentifier><Values>{values}</Values><DataSets>{sets}</DataSets></SerialisedTask>"))
}

/// The files of the archive, in the order the program writes them.
pub fn files() -> Files {
    let column = |id: &str, name: &str| {
        format!("<SerialisedFlowParameter><Id>{id}</Id><DisplayName>{name}</DisplayName></SerialisedFlowParameter>")
    };
    let method = column("cccccccc-0000-4000-8000-000000000001", "Weight")
        + &column("CCCCCCCC-0000-4000-8000-000000000002", "Tray");
    let method = document(&format!("<SerialisedMethod>{method}</SerialisedMethod>"));
    let first = [
        ("7", "Vario Results", 0, 59),
        ("5", "Acquire", 30, 50),
        ("4", "Acquire", 0, 24),
    ];
    let named = |n: &str, b: Vec<u8>| (n.to_string(), b);
    vec![
        named("4.hdf5", N2.to_vec()),
        named("5.hdf5", CO2.to_vec()),
        named("9.hdf5", CO2.to_vec()),
        named("Info", document("<Info/>")),
        named("Method_3", method),
        named("ProcessingList_2", list()),
        // the second to run comes first in the archive
        named(
            &format!("Task_{SECOND}"),
            task("standard", "2024-03-01T10:20", &[("9", "Acquire", 0, 20)]),
        ),
        named(
            &format!("Task_{FIRST}"),
            task("leaf α", "2024-03-01T10:10", &first),
        ),
        named(
            "Task_11111111-0000-4000-8000-000000000003",
            task("pause", "2024-03-01T10:15", &[]),
        ),
    ]
}

/// The files as an archive.
pub fn pack(files: &Files) -> Vec<u8> {
    let all: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
    mzlab_core::zip::zip_stored(&all).unwrap()
}

pub fn run() -> Vec<u8> {
    pack(&files())
}
