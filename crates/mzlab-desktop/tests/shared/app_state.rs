//! Shared: an app with its data and its indexes in a folder of the test.

use std::path::Path;

use mzlab_desktop::State;

pub fn state(data: &Path) -> State {
    let st = State::new();
    st.set_data_folder(data.join("app"));
    st.set_index_folder(data.join("idx")).unwrap();
    st
}
