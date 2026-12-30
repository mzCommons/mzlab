//! The tools of the assistant for the spectral libraries: what fits the open files and what is installed, download packages of the catalogue, search the
//! installed ones in a match step. The page answers them (`flow/lazy/flow-llm-libraries.js`) with the pick of `mzlab_lib::pick`. A download adds a verified
//! file and never replaces one of the user, so its class is `ui`: no question at L1, refused at L0.
use crate::tools::Class::{Edit, Read, Ui};
use crate::tools::{object, s, tool, Tool};

#[rustfmt::skip]
pub(crate) fn tools() -> Vec<Tool> {
    let ids = format!("{{\"type\":\"array\",\"maxItems\":16,\"items\":{},\"description\":\"Ids of library_list; without it the recommended packages.\"}}", s("Id of a package."));
    let mode = "{\"enum\":[\"pos\",\"neg\"],\"description\":\"Needed only when the files have both.\"}".to_string();
    vec![
        tool("library_list", Read, "Spectral libraries: the packages the program recommends for the MS2 of the open files, with size, licence and caution, the others, and those installed. no_ms2 = a library is of no use for these files.", object(&[], &[])),
        tool("library_download", Ui, "Download and install library packages. The user sees size, licence and progress and can stop it. Refused when the open files have no MS2.", object(&[("ids", ids)], &[])),
        tool("library_use", Edit, "Search the installed libraries of an ion mode in a step spectra.match or table.match of the plan.", object(&[("instance", s("Id of the step in the plan.")), ("ion_mode", mode)], &["instance"])),
    ]
}
