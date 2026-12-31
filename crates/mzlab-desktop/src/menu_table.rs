//! The menu bar of the app as data (macOS shows it; `menu.rs` builds the native menu from this table). Every `Page` item is an action the page
//! already has (`shim/desktop-menu.js` runs it by the id; `cmd.<id>` is the command `<id>` of `BARRA.commands`, the list the toolbar and Search use);
//! every `Native` item is handled here. No webview needed: the table is tested on its own.

const fn page(id: &'static str, label: &'static str, accel: Option<&'static str>) -> Entry {
    Entry::Item(Item {
        id,
        label,
        accel,
        run: Run::Page,
        files: false,
    })
}
/// A page item that needs open files: grey until the page says that it can run (`menu_state`).
const fn data(id: &'static str, label: &'static str, accel: Option<&'static str>) -> Entry {
    Entry::Item(Item {
        id,
        label,
        accel,
        run: Run::Page,
        files: true,
    })
}
const fn native(id: &'static str, label: &'static str, accel: Option<&'static str>) -> Entry {
    Entry::Item(Item {
        id,
        label,
        accel,
        run: Run::Native,
        files: false,
    })
}

// One constant per menu, in the order of the bar (after the application menu `mzLab`).
const APP: &[Entry] = &[
    Entry::Std(Std::About),
    Entry::Sep,
    page("app.settings", "Settings…", Some("CmdOrCtrl+,")),
    Entry::Sep,
    Entry::Std(Std::Services),
    Entry::Sep,
    Entry::Std(Std::Hide),
    Entry::Std(Std::HideOthers),
    Entry::Std(Std::ShowAll),
    Entry::Sep,
    Entry::Std(Std::Quit),
];

const FILE: &[Entry] = &[
    page("file.open", "Open Files…", Some("CmdOrCtrl+O")),
    page("file.folder", "Open Folder…", Some("CmdOrCtrl+Shift+O")),
    page("file.link", "Open from Link…", None),
    data("file.session", "Reopen Last Session", None),
    Entry::Sub(
        "Try Example Files",
        &[
            Entry::Sub(
                "LC · Low Resolution",
                &[
                    page("file.example.full", "Full scan series", None),
                    page("file.example.ms2", "MS2 spectra", None),
                    page("file.example.mrm", "MRM standards", None),
                ],
            ),
            Entry::Sub(
                "LC · High Resolution",
                &[page("file.example.hrms", "High-resolution series", None)],
            ),
            Entry::Sub("GC", &[page("file.example.gc", "GC-MS (EI) run", None)]),
        ],
    ),
    Entry::Sep,
    data("cmd.savechart", "Save Chart…", None),
    data("file.export", "Export Report…", Some("CmdOrCtrl+E")),
    Entry::Sep,
    data(
        "file.closeall",
        "Close All Files",
        Some("CmdOrCtrl+Shift+W"),
    ),
    Entry::Std(Std::CloseWindow),
];

const EDIT: &[Entry] = &[
    Entry::Std(Std::Undo),
    Entry::Std(Std::Redo),
    Entry::Sep,
    Entry::Std(Std::Cut),
    Entry::Std(Std::Copy),
    Entry::Std(Std::Paste),
    Entry::Std(Std::SelectAll),
    Entry::Sep,
    page("cmd.search", "Search…", Some("CmdOrCtrl+K")),
];

const VIEW: &[Entry] = &[
    page("view.data", "Data", Some("CmdOrCtrl+1")),
    page("view.flow", "Flow", Some("CmdOrCtrl+2")),
    page("view.draw", "Drawing", Some("CmdOrCtrl+3")),
    Entry::Sep,
    data(
        "view.sidebar",
        "Show or Hide Side Panels",
        Some("CmdOrCtrl+B"),
    ),
    Entry::Sub(
        "Theme",
        &[
            page("view.theme.auto", "Match System", None),
            page("view.theme.light", "Light", None),
            page("view.theme.dark", "Dark", None),
        ],
    ),
    Entry::Sep,
    native("view.zoom.in", "Zoom In", Some("CmdOrCtrl+=")),
    native("view.zoom.out", "Zoom Out", Some("CmdOrCtrl+-")),
    native("view.zoom.reset", "Actual Size", Some("CmdOrCtrl+0")),
    Entry::Sep,
    Entry::Std(Std::Fullscreen),
];

// No single-letter key of the charts (X, I...) here: as a menu key it would be taken from the text fields too.
const CHART: &[Entry] = &[
    data("cmd.chrom", "Add Chromatogram", None),
    data("cmd.spec", "Add Spectrum", None),
    data("cmd.map", "Add RT-m/z Map", None),
    data("cmd.mrm", "Add MRM Transitions", None),
    Entry::Sep,
    data("cmd.xic", "Extract Ion (XIC)…", None),
    data("cmd.compare", "Compare Files…", None),
    data("cmd.smooth", "Smoothing", None),
    Entry::Sep,
    data("cmd.gradient", "Show Gradient", None),
    data("cmd.pressure", "Show Pressure", None),
    Entry::Sep,
    data("cmd.method", "Acquisition Method…", None),
    data("cmd.closeall", "Close All Panels", None),
];

const TOOLS: &[Entry] = &[
    data("cmd.idn", "MS² Search", None),
    page("cmd.libs", "Spectral Libraries…", None),
    Entry::Sep,
    data("cmd.cmp", "Elemental Composition", None),
    data("cmd.iso", "Isotope Simulation", None),
    page("cmd.pep", "Peptide", None),
    page("cmd.addloss", "Adducts && Losses", None), // the menu library reads one & as a key mark
    Entry::Sep,
    data("cmd.hdr", "Scan Header", None),
    data("cmd.lst", "Scan List", None),
    data("cmd.alb", "Precursor Tree", None),
    data("cmd.gra", "Fragmentation Graph", None),
    Entry::Sep,
    page("cmd.calc", "Calculator", None),
    page("cmd.ptable", "Periodic Table", None),
];

const WINDOW: &[Entry] = &[Entry::Std(Std::Minimize), Entry::Std(Std::Maximize)];

const HELP: &[Entry] = &[
    page("help.tour", "Take the Tour", None),
    page("cmd.keys", "Keyboard Shortcuts", None),
    Entry::Sep,
    native("help.cite", "How to Cite mzLab…", None),
    Entry::Sep,
    page("help.update", "Check for Updates…", None),
    page("help.bug", "Report a Problem…", None),
    page("help.suggest", "Send a Suggestion…", None),
    native("help.site", "mzLab Website", None),
];

/// The menus, left to right after the application menu (`mzLab`).
pub const MENUS: &[Menu] = &[
    Menu {
        title: "mzLab",
        entries: APP,
    },
    Menu {
        title: "File",
        entries: FILE,
    },
    Menu {
        title: "Edit",
        entries: EDIT,
    },
    Menu {
        title: "View",
        entries: VIEW,
    },
    Menu {
        title: "Chart",
        entries: CHART,
    },
    Menu {
        title: "Tools",
        entries: TOOLS,
    },
    Menu {
        title: "Window",
        entries: WINDOW,
    },
    Menu {
        title: "Help",
        entries: HELP,
    },
];

/// Who runs an item when it is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    /// The page: the id is emitted as the `menu-action` event and `shim/desktop-menu.js` answers it.
    Page,
    /// This side (`menu.rs`).
    Native,
}

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    /// Tauri accelerator text (`CmdOrCtrl+O`); none for an item without a key.
    pub accel: Option<&'static str>,
    pub run: Run,
    /// Grey at the start: it needs open files.
    pub files: bool,
}

/// The system's own items (undo, copy, hide, quit…): they keep the system's labels and keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Std {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Fullscreen,
    Minimize,
    Maximize,
    CloseWindow,
}

#[derive(Clone, Copy, Debug)]
pub enum Entry {
    Item(Item),
    Std(Std),
    Sub(&'static str, &'static [Entry]),
    Sep,
}

pub struct Menu {
    pub title: &'static str,
    pub entries: &'static [Entry],
}

/// Every item of the table, submenus included.
pub fn items() -> Vec<Item> {
    fn walk(es: &[Entry], out: &mut Vec<Item>) {
        for e in es {
            match e {
                Entry::Item(i) => out.push(*i),
                Entry::Sub(_, sub) => walk(sub, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for m in MENUS {
        walk(m.entries, &mut out);
    }
    out
}

/// The page items that can turn grey: the ones that need files and every command of the page (Peptide or the libraries follow the page too).
pub fn state_ids() -> Vec<&'static str> {
    items()
        .into_iter()
        .filter(|i| i.files || i.id.starts_with("cmd."))
        .map(|i| i.id)
        .collect()
}

/// Windows and Linux have no menu bar: they get the same keys through the page (`shim/desktop-menu.js`). macOS binds them in its menu;
/// its list only feeds the shortcuts help (`help_keys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

/// One key: the item it runs (`std.*` for the system's own items) and the combination, `Ctrl+Shift+O` style.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Key {
    pub id: &'static str,
    pub combo: String,
}

/// Items whose key the page already has everywhere (`mzlab/web/azioni-tasti.js`: Ctrl+O, Ctrl+E; `carica.js`: Ctrl+K), so the shim must not run them a second time.
pub const PAGE_OWNS: &[&str] = &["file.open", "file.export", "cmd.search"];
/// Items with a key on macOS and none here, and why (a test fails for any other).
pub const NO_KEY_HERE: &[(&str, &str)] = &[
    (
        "view.zoom.in",
        "the zoom of the interface is the page's own (Ctrl and +)",
    ),
    (
        "view.zoom.out",
        "the zoom of the interface is the page's own (Ctrl and -)",
    ),
    (
        "view.zoom.reset",
        "the zoom of the interface is the page's own (Ctrl and 0)",
    ),
];

/// The keys of a system, derived from the table: Cmd stays Cmd on macOS and becomes Ctrl elsewhere; the system's own items have the keys
/// written here (macOS: Ctrl+Cmd+F full screen, Cmd+W close, Cmd+Q quit; elsewhere F11, Ctrl+W, Ctrl+Q on Linux only; Alt+F4 is the system's).
pub fn keys(os: Os) -> Vec<Key> {
    let cmd = if os == Os::Mac { "Cmd" } else { "Ctrl" };
    let mut out: Vec<Key> = items()
        .into_iter()
        .filter(|i| i.run == Run::Page && !PAGE_OWNS.contains(&i.id))
        .filter_map(|i| {
            i.accel.map(|a| Key {
                id: i.id,
                combo: a.replace("CmdOrCtrl", cmd),
            })
        })
        .collect();
    let std = |id, combo: &str| Key {
        id,
        combo: combo.to_string(),
    };
    if os == Os::Mac {
        out.push(std("std.fullscreen", "Ctrl+Cmd+F"));
        out.push(std("std.close", "Cmd+W"));
        out.push(std("std.quit", "Cmd+Q"));
        return out;
    }
    out.push(std("std.fullscreen", "F11"));
    out.push(std("std.close", "Ctrl+W"));
    if os == Os::Linux {
        out.push(std("std.quit", "Ctrl+Q"));
    }
    out
}

/// The list of the shortcuts help: `keys` plus the three zoom keys of the interface. They are not in `keys` because the shim (Windows, Linux) and
/// the native menu (macOS) already bind them; the help only has to show them with the modifier of the system.
pub fn help_keys(os: Os) -> Vec<Key> {
    let cmd = if os == Os::Mac { "Cmd" } else { "Ctrl" };
    let mut out = keys(os);
    out.extend(
        items()
            .into_iter()
            .filter(|i| i.id.starts_with("view.zoom."))
            .filter_map(|i| {
                i.accel.map(|a| Key {
                    id: i.id,
                    combo: a.replace("CmdOrCtrl", cmd),
                })
            }),
    );
    out
}

/// What a zoom item asks of `zoom_level::next`, the same steps as the keys of the page; `None` for any other item.
pub fn zoom_action(id: &str) -> Option<&'static str> {
    match id {
        "view.zoom.in" => Some("in"),
        "view.zoom.out" => Some("out"),
        "view.zoom.reset" => Some("reset"),
        _ => None,
    }
}

/// The website the Help menu opens.
pub const SITE: &str = "https://mzcommons.github.io/mzlab/";

#[cfg(test)]
#[path = "menu_table_tests.rs"]
mod tests;
