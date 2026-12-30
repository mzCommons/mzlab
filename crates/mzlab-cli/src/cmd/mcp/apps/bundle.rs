//! The extension file for Claude Desktop (MCPB spec 0.3): a manifest that starts the program already installed, so an update of mzLab needs no new
//! extension. The release also has bundles that carry the program (`tools/package_indexes.py`); same name, so one takes the place of the other.

use mzlab_core::zip::zip_stored;

use crate::extract::jstr;

const ABOUT: &str = "Read mass spectrometry files on this computer: chromatograms, spectra, peaks, tables. mzLab reads and writes only inside the work folder.";
const NOTE: &str = "This extension starts the mzLab program installed on this computer.\n";

pub(super) fn build(exe: &str, args: &[String]) -> Result<Vec<u8>, String> {
    let os = if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };
    let args: Vec<String> = args.iter().map(|a| jstr(a)).collect();
    let m = format!(
        "{{\n  \"manifest_version\": \"0.3\",\n  \"name\": \"mzlab\",\n  \"display_name\": \"mzLab\",\n  \"version\": {},\n  \"description\": {},\n  \
         \"author\": {{\"name\": \"mzLab contributors\", \"url\": \"https://github.com/mzCommons/mzlab\"}},\n  \"license\": \"MIT\",\n  \
         \"server\": {{\n    \"type\": \"binary\",\n    \"entry_point\": \"server/about.txt\",\n    \"mcp_config\": {{\"command\": {}, \"args\": [{}]}}\n  }},\n  \
         \"tools_generated\": true,\n  \"compatibility\": {{\"platforms\": [\"{os}\"]}}\n}}\n",
        jstr(env!("CARGO_PKG_VERSION")),
        jstr(ABOUT),
        jstr(exe),
        args.join(", ")
    );
    zip_stored(&[
        ("manifest.json", m.as_bytes()),
        ("server/about.txt", NOTE.as_bytes()),
    ])
}
