//! Shared: the text of an answer of the app.

use mzlab_desktop::rpc::Answer;

pub fn text(a: Answer) -> String {
    match a {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}
