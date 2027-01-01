//! The `peak` group: peaks of a trace, automatic or by hand, and the manual integration tables.

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[
    Entry::new("peak auto", "mzlab-cli peak auto TRACE.csv|- [--from MIN --to MIN] [--baseline zero|edges|line] [--set N=V...]   HR peaks", crate::peaks_auto_cmd::run).schema("peak-auto/1"),
    Entry::new("peak auto-lr", "mzlab-cli peak auto-lr TRACE.csv|- [--from MIN --to MIN] [--split drop|valley] [--set N=V...]   SIM/MRM peaks", crate::peaks_auto_lr_cmd::run).schema("peak-auto-lr/1"),
    Entry::new("peak noise", "mzlab-cli peak noise TRACE.csv|- [--rt A,B] [--set N=V...] [--ions] [--scan-type K]   noise floor, S/N", crate::peak_noise_cmd::run).schema("noise-floor/1").exits(&[0, 1, 2, 4]),
    Entry::new("peak candidates", "mzlab-cli peak candidates TRACE.csv|- [--set N=V...]   real-elution peaks", crate::plain::peak_candidates_cmd::run).schema("trace-candidates/1").exits(&[0, 2, 4]),
    Entry::new("peak alkanes", "mzlab-cli peak alkanes FILE [--first N] [--method linear|log] [--t0 MIN] [--sample ID] [--out PATH]   n-alkane series", crate::plain::alkanes_cmd::run).schema("ri-ladder/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("peak qc", "mzlab-cli peak qc FILE... --mz M --rt MIN [--win MIN] [--ppm P | --da D] [--roles R,...] [--ratio] [--thr T] [--ms-level N] [--sample LIST] [--out PATH]   control ion", crate::plain::peak_qc_cmd::run).schema("qaqc/1").exits(&[0, 1, 2, 3, 4, 5, 6]),
    Entry::new("peak edges", "mzlab-cli peak edges TRACE.csv|- --at MIN [--noise mad|rms|manual] [--set N=V...]   peak limits", crate::peaks_edges_cmd::run),
    Entry::new("peak area", "mzlab-cli peak area TRACE.csv|- --from MIN --to MIN [--baseline zero|edges|line] [--blank B.csv...] [--set N=V...]   one peak", crate::plain::peak_area_cmd::run),
    Entry::new("peak window", "mzlab-cli peak window TRACE.csv|- --end MIN --other MIN (--at MIN | --step N)   dragged window end", crate::plain::peak_window_cmd::run)
        .examples(&[
            "mzlab-cli peak window trace.csv --end 1 --other 0 --step 1",
            "mzlab-cli peak window trace.csv --end 1 --other 0 --at 2",
        ]),
    Entry::new("peak split", "mzlab-cli peak split FILE... --tr J --a MIN --b MIN [--baseline zero|edges|line] [--split auto|MIN,...]   split at valleys", crate::plain::peak_split_cmd::run),
    Entry::new("peak table", "mzlab-cli peak table (FILE... | --traces PATH...) (--auto | --windows PATH) [--with-table] [--columns sn,fig,quality,state,auto] [--max-shift MIN] [--rt-ref MZ@RT[:S]] [--json] [--out FILE]   peaks of many files (.xlsx)", crate::manual_table_cmd::run).exits(&[0, 1, 2, 3, 4, 8]),
];
