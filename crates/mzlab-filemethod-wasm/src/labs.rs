//! The methods of the session (`.dam`, Waters `.EXP`, Shimadzu `.lcm`, the documents of Thermo `.meth` files) and the gradients: `api/method`, `api/method_warnings`,
//! `api/gradient` and the `method/1` of the method preselected for an item. The worker keeps one `Labs` while methods are loaded (`rust-worker-lab.js`); how an item was
//! acquired (`data`) is the text of `Engine.item_method`. The app answers the same routes with the same functions of `mzlab-core` (`rpc_lr.rs`, `rpc_metodo.rs`).
use crate::error_json;
use mzlab_core::gradient::{self, Gradient};
use mzlab_core::json::{self, Out};
use mzlab_core::labmethods::{self, Lab};
use wasm_bindgen::prelude::*;

/// The loaded methods, oldest first, each with the size of its file.
#[wasm_bindgen]
#[derive(Default)]
pub struct Labs {
    labs: Vec<Lab>,
    sizes: Vec<u64>,
}

#[wasm_bindgen]
impl Labs {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Labs {
        Labs::default()
    }

    /// Loads (or replaces) the method `name` (the bytes of a `.dam`, a Waters `.EXP` or a Shimadzu `.lcm`); a file that cannot be read is kept with the reason.
    pub fn put(&mut self, name: &str, data: Vec<u8>) {
        let size = data.len() as u64;
        self.push(Lab::read(name, data), size);
    }

    /// Loads (or replaces) the Thermo method `name` (`.meth`) from its `method/1` document, read from the file by the readers module.
    pub fn put_doc(&mut self, name: &str, doc: &[u8], size: f64) {
        self.push(Lab::read_doc(name, doc), size as u64);
    }

    /// `App.methods()`: `[{name, size, info}]`, oldest first.
    pub fn list(&self) -> String {
        let mut o = Out::default();
        o.raw("[");
        for (i, (l, size)) in self.labs.iter().zip(&self.sizes).enumerate() {
            o.raw(if i > 0 { "," } else { "" });
            l.write_listed(*size, &mut o);
        }
        o.raw("]");
        o.0
    }

    /// `/api/method_warnings`; `have` = JSON array of the experiment types of the open items (sorted).
    pub fn warnings(&self, have: &str) -> Result<String, JsValue> {
        let v = json::parse(have.as_bytes()).map_err(|e| error_json(&e))?;
        let have: Vec<String> = v
            .arr()
            .iter()
            .filter_map(|x| x.str().map(String::from))
            .collect();
        Ok(labmethods::warnings_json(&self.labs, &have))
    }

    /// `/api/method` of the item `item` (`name` or `name#tag`).
    pub fn method(&self, data: &str, item: &str) -> Result<String, JsValue> {
        labmethods::method_json(data, &self.labs, item).map_err(|e| error_json(&e))
    }

    /// `App.gradient` without the typed one: the pump program of the method preselected for the item, `"null"` when it has none.
    pub fn gradient(&self, data: &str, item: &str) -> Result<String, JsValue> {
        labmethods::pick(data, &self.labs, item)
            .and_then(|pick| gradient::from_dam(labmethods::lc_of(&self.labs, pick)))
            .map(|g| g.map_or_else(|| "null".to_string(), |g| text(&g)))
            .map_err(|e| error_json(&e))
    }

    /// `method/1` of the method preselected for the item `item`; `""` when there is none, or it cannot be read.
    pub fn document(&self, data: &str, item: &str) -> Result<String, JsValue> {
        labmethods::document(data, &self.labs, item).map_err(|e| error_json(&e))
    }
}

impl Labs {
    fn push(&mut self, lab: Lab, size: u64) {
        if let Some(i) = self.labs.iter().position(|l| l.name == lab.name) {
            self.labs.remove(i);
            self.sizes.remove(i);
        }
        self.labs.push(lab);
        self.sizes.push(size);
    }
}

fn text(g: &Gradient) -> String {
    let mut o = Out::default();
    g.write(&mut o);
    o.0
}

/// `/api/gradient_parse` and the text/model forms of `POST /api/gradient`: `fmt` = `course`, `chromeleon` or `csv` (with `text`), or `model`
/// (`text` is the JSON of the model); the gradient model as JSON.
#[wasm_bindgen]
pub fn gradient_make(fmt: &str, text_in: &str) -> Result<String, JsValue> {
    let g = match fmt {
        "course" => gradient::course(),
        "chromeleon" => mzlab_core::chromeleon::parse(text_in),
        "model" => json::parse(text_in.as_bytes()).and_then(|v| gradient::model_from_json(&v)),
        _ => gradient::parse_csv(text_in),
    };
    g.map(|g| text(&g)).map_err(|e| error_json(&e))
}
