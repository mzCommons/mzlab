//! «Open data files with mzLab»: the kinds of file the app offers to open with a double click, in groups by maker, and what the page shows of them (on, or the
//! program that opens them now). How a system is asked and told: `assoc_linux.rs`, `assoc_mac.rs`, `assoc_win.rs`, chosen by `assoc_os.rs`.
//! Nothing here changes a file type before the user turns a group on.

use serde::Serialize;

/// A kind of file offered to the system as «open with mzLab».
#[derive(Debug, PartialEq)]
pub struct Kind {
    /// what the page shows, with the dot (the companion of a `.wiff` keeps its two extensions)
    pub label: &'static str,
    /// the class of the Windows installer: `name` in `fileAssociations`
    pub class: &'static str,
    pub mime: &'static str,
    pub group: &'static str,
}

impl Kind {
    /// The last extension, lower case, without the dot: what macOS, Windows and the bundle see.
    pub fn ext(&self) -> String {
        let last = self.label.rsplit('.').next().unwrap_or_default();
        last.to_ascii_lowercase()
    }
}

const fn kind(
    group: &'static str,
    label: &'static str,
    class: &'static str,
    mime: &'static str,
) -> Kind {
    Kind {
        label,
        class,
        mime,
        group,
    }
}

/// The kinds of `fileAssociations` of `tauri.conf.json` (`tests/assoc.rs` compares them), by group in the order of the page. Left out: the types that mostly
/// belong to something else (netCDF, Thermo methods, Chromeleon backups) and the drawings, which are no data; all keep «Open with».
/// Waters, Agilent and Bruker data are folders, which no system opens this way.
#[rustfmt::skip]
pub const KINDS: [Kind; 40] = [
    kind("open", ".mzML", "mzML", "application/x-mzml"),
    kind("open", ".mzXML", "mzXML", "application/x-mzxml"),
    kind("open", ".mzMLb", "mzMLb", "application/x-mzmlb"),
    kind("open", ".imzML", "imzML", "application/x-imzml"),
    kind("open", ".mzdata", "mzData", "application/x-mzdata"),
    kind("open", ".mz5", "mz5", "application/x-mz5"),
    kind("open", ".mzpeak", "mzPeak", "application/x-mzpeak"),
    kind("open", ".mzdb", "mzDB", "application/x-mzdb"),
    kind("open", ".gaml", "GAML", "application/x-gaml"),
    kind("open", ".animl", "AnIML", "application/x-animl"),
    kind("thermo", ".raw", "raw", "application/x-thermo-raw"),
    kind("sciex", ".wiff", "wiff", "application/x-sciex-wiff"),
    kind("sciex", ".wiff.scan", "wiff.scan", "application/x-sciex-wiff-scan"),
    kind("sciex", ".t2d", "T2D", "application/x-sciex-t2d"),
    kind("shimadzu", ".lcd", "lcd", "application/x-shimadzu-lcd"),
    kind("shimadzu", ".qgd", "qgd", "application/x-shimadzu-qgd"),
    kind("shimadzu", ".gcd", "gcd", "application/x-shimadzu-gcd"),
    kind("bruker", ".xms", "XMS", "application/x-varian-xms"),
    kind("bruker", ".sms", "SMS", "application/x-varian-sms"),
    kind("bruker", ".u2", "u2", "application/x-bruker-u2"),
    kind("other", ".uep", "UEP", "application/x-waters-uep"),
    kind("other", ".uimf", "UIMF", "application/x-uimf"),
    kind("other", ".mbi", "MBI", "application/x-mbi"),
    kind("other", ".jpf", "JPF", "application/x-jeol-jpf"),
    kind("other", ".ffc", "ffc", "application/x-jeol-fastflight"),
    kind("other", ".peg", "PEG", "application/x-leco-peg"),
    kind("other", ".smp", "SMP", "application/x-leco-smp"),
    kind("other", ".mea", "MEA", "application/x-mea"),
    kind("other", ".itm", "itm", "application/x-iontof-itm"),
    kind("other", ".ita", "ita", "application/x-iontof-ita"),
    kind("other", ".itmx", "itmx", "application/x-iontof-itmx"),
    kind("other", ".itax", "itax", "application/x-iontof-itax"),
    kind("other", ".epos", "epos", "application/x-atom-probe-epos"),
    kind("other", ".rhit", "rhit", "application/x-atom-probe-rhit"),
    kind("other", ".mcd", "mcd", "application/x-hyperion-mcd"),
    kind("other", ".qmp", "qmp", "application/x-pfeiffer-qmp"),
    kind("other", ".sac", "sac", "application/x-quadstar-sac"),
    kind("other", ".datx", "datx", "application/x-advion-datx"),
    kind("other", ".iarc", "IARC", "application/x-elementar-iarc"),
    kind("other", ".icp", "icp", "application/x-agilent-icp"),
];

/// Not offered on a Mac: macOS declares `.jpf` as JPEG 2000 (`public.jpeg-2000`), so turning it on would also take the `.jp2` pictures.
pub fn offered(system: &str, k: &Kind) -> bool {
    !(system == "mac" && k.label == ".jpf")
}

/// The kinds that decide whether the app asks at a start: the ones nearly every user has. A rare type of another program is no reason to ask.
pub const ASKED: [&str; 4] = [".mzML", ".raw", ".wiff", ".wiff.scan"];

/// Who opens a kind now: mzLab, or another program by its name (none when nobody does, or the system gives no name).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seen {
    pub ours: bool,
    pub by: Option<String>,
}

/// A row of the page.
#[derive(Serialize, Debug, PartialEq)]
pub struct Group {
    pub id: &'static str,
    pub kinds: Vec<&'static str>,
    /// how many of `kinds` open with mzLab
    pub on: usize,
    /// the programs that open the others
    pub by: Vec<String>,
}

/// What the page gets. `left`: the kinds that are not as the user just asked (Windows wants the user to confirm, or no other program can take a type back).
#[derive(Serialize, Debug, PartialEq)]
pub struct Table {
    pub system: &'static str,
    pub groups: Vec<Group>,
    pub left: Vec<&'static str>,
}

/// The kinds of the groups in `ids`.
pub fn kinds_of(ids: &[String]) -> Vec<&'static Kind> {
    KINDS
        .iter()
        .filter(|k| ids.iter().any(|i| i == k.group))
        .collect()
}

/// `seen` goes with `KINDS`; `asked`: the groups just turned on or off.
pub fn table(system: &'static str, seen: &[Seen], asked: Option<(&[String], bool)>) -> Table {
    let mut groups: Vec<Group> = Vec::new();
    let mut left = Vec::new();
    for (k, s) in KINDS.iter().zip(seen).filter(|(k, _)| offered(system, k)) {
        if groups.last().is_none_or(|g| g.id != k.group) {
            groups.push(Group {
                id: k.group,
                kinds: Vec::new(),
                on: 0,
                by: Vec::new(),
            });
        }
        if let Some(g) = groups.last_mut() {
            g.kinds.push(k.label);
            g.on += usize::from(s.ours);
            if let Some(b) = s.by.as_ref().filter(|b| !s.ours && !g.by.contains(b)) {
                g.by.push(b.clone());
            }
        }
        if asked.is_some_and(|(ids, on)| s.ours != on && ids.iter().any(|i| i == k.group)) {
            left.push(k.label);
        }
    }
    Table {
        system,
        groups,
        left,
    }
}

/// Is mzLab already the program that opens the usual kinds (`ASKED`)? `unknown`: the system gives no answer, so the app does not ask.
#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    Default,
    Other,
    Unknown,
}

pub fn standing_of(seen: Option<&[Seen]>) -> Standing {
    let Some(seen) = seen else {
        return Standing::Unknown;
    };
    let mut usual = KINDS
        .iter()
        .zip(seen)
        .filter(|(k, _)| ASKED.contains(&k.label));
    if usual.all(|(_, s)| s.ours) {
        Standing::Default
    } else {
        Standing::Other
    }
}
