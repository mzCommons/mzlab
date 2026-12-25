//! The file-level metadata of the archive (`metadata` of `mzpeak_index.json`) from the head of the mzML and its run.
use mzlab_core::json::Out;

use super::dom::El;
use super::param::{json_list, opt, params, Param, Seen};
use super::rows::File;

/// The draft of the specification this module writes.
pub const VERSION: &str = "0.9.0";
/// The vocabularies whose release is fixed here: the PSI-MS one is the table that gives the terms their kind.
const CVS: [[&str; 4]; 2] = [
    [
        "MS",
        "Proteomics Standards Initiative Mass Spectrometry Ontology",
        "http://purl.obolibrary.org/obo/ms/4.2.6/psi-ms.obo",
        "4.2.6",
    ],
    [
        "UO",
        "Units of measurement ontology",
        "http://purl.obolibrary.org/obo/uo/releases/2026-01-16/uo.obo",
        "2026-01-16",
    ],
];

/// The parts of the metadata as JSON texts, by key.
#[derive(Default)]
pub struct Head {
    pub parts: Vec<(&'static str, String)>,
    cvs: Vec<[String; 4]>,
    /// What the run refers to when it names nothing.
    source: String,
    processing: String,
}

/// `items` as a JSON list, each one written by `one`.
fn array<T>(o: &mut Out, items: impl IntoIterator<Item = T>, mut one: impl FnMut(&mut Out, T)) {
    o.raw("[");
    for (i, x) in items.into_iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" });
        one(o, x);
    }
    o.raw("]");
}

fn text_of(f: impl FnOnce(&mut Out)) -> String {
    let mut o = Out::default();
    f(&mut o);
    o.0
}

fn attr<'a>(e: &'a El, k: &str) -> &'a str {
    e.attr(k).unwrap_or_default()
}

/// An id that `list` does not have.
fn free(list: &[El], id: &str) -> String {
    let mut id = id.to_string();
    while list.iter().any(|e| attr(e, "id") == id) {
        id.push('_');
    }
    id
}

/// `{"id":…` with the parameters of `e`, left open.
fn object(o: &mut Out, e: &El, f: &mut File) {
    o.raw("{\"id\":").str(attr(e, "id")).raw(",\"parameters\":");
    json_list(o, &params(e, &f.groups, &mut f.seen));
}

fn refs(e: &El, list: &str) -> String {
    text_of(|o| array(o, e.items(list), |o, r| _ = o.str(attr(r, "ref"))))
}

/// The programs of the file, then mzLab (`own`) and, when a step names none, one that is not known (`lost`).
fn programs(software: &[El], own: &str, lost: Option<&String>, f: &mut File) -> String {
    f.seen.term("MS:");
    let custom = Param::new("MS:1000799", "custom unreleased software tool", "mzLab");
    text_of(|o| {
        array(o, software, |o, s| {
            object(o, s, f);
            o.raw(",\"version\":").str(attr(s, "version")).raw("}");
        });
        o.0.pop();
        let mut add = |id: &str, version: &str, p: &[Param]| {
            o.raw(if o.0.len() > 1 {
                ",{\"id\":"
            } else {
                "{\"id\":"
            })
            .str(id);
            o.raw(",\"version\":").str(version).raw(",\"parameters\":");
            json_list(o, p);
            o.raw("}");
        };
        add(own, env!("CARGO_PKG_VERSION"), &[custom]);
        if let Some(lost) = lost {
            add(lost, "", &[]);
        }
        o.raw("]");
    })
}

impl Head {
    /// Reads `<mzML>` before its run. `name` is the name of the file.
    pub fn new(e: &El, name: &str, f: &mut File) -> Head {
        let mut h = Head::default();
        for g in e.items("referenceableParamGroupList") {
            f.groups.insert(attr(g, "id").into(), g.kids.clone());
        }
        let cv = |c: &El| ["id", "fullName", "URI", "version"].map(|k| attr(c, k).to_string());
        h.cvs = e.items("cvList").iter().map(cv).collect();
        let description = h.description(e, name, f);
        h.parts.push(("file_description", description));
        let software = e.items("softwareList");
        let own = free(software, "mzLab");
        let lost = free(software, "unknown");
        let mut missing = false;
        let mut used = |r: Option<&str>| -> String {
            missing |= r.is_none();
            r.unwrap_or(&lost).to_string()
        };
        let instruments = text_of(|o| {
            array(
                o,
                e.items("instrumentConfigurationList").iter().enumerate(),
                |o, (i, c)| {
                    f.instruments.insert(attr(c, "id").into(), i as i64);
                    o.raw("{\"id\":").int(i as i64).raw(",\"parameters\":");
                    json_list(o, &params(c, &f.groups, &mut f.seen));
                    o.raw(",\"components\":");
                    let list = c.items("componentList").iter().zip(1..);
                    array(o, list, |o, (k, order)| component(o, k, order, f));
                    let sw = c.kid("softwareRef").and_then(|r| r.attr("ref"));
                    o.raw(",\"software_id\":")
                        .str(&used(sw))
                        .raw(",\"scan_settings_id\":");
                    opt(o, attr(c, "scanSettingsRef"));
                    o.raw("}");
                },
            );
        });
        h.parts.push(("instrument_configuration_list", instruments));
        let methods = h.methods(e, &own, &mut used, f);
        h.parts.push(("data_processing_method_list", methods));
        let software = programs(software, &own, missing.then_some(&lost), f);
        h.parts.push(("software_list", software));
        h.samples_and_settings(e, f);
        h
    }

    fn samples_and_settings(&mut self, e: &El, f: &mut File) {
        let samples = text_of(|o| {
            array(o, e.items("sampleList"), |o, s| {
                object(o, s, f);
                o.raw(",\"name\":").str(attr(s, "name")).raw("}");
            });
        });
        self.parts.push(("sample_list", samples));
        let settings = text_of(|o| {
            array(o, e.items("scanSettingsList"), |o, s| {
                object(o, s, f);
                o.raw(",\"source_file_ids\":")
                    .raw(&refs(s, "sourceFileRefList"));
                o.raw(",\"targets\":");
                array(o, s.items("targetList"), |o, t| {
                    o.raw("{\"parameters\":");
                    json_list(o, &params(t, &f.groups, &mut f.seen));
                    o.raw("}");
                });
                o.raw("}");
            });
        });
        self.parts.push(("scan_settings_list", settings));
    }

    fn description(&mut self, e: &El, name: &str, f: &mut File) -> String {
        let none = El::default();
        let d = e.kid("fileDescription").unwrap_or(&none);
        let files = d.items("sourceFileList");
        self.source = files.first().map_or("mzML", |s| attr(s, "id")).into();
        text_of(|o| {
            o.raw("{\"contents\":");
            let c = d.kid("fileContent").unwrap_or(&none);
            json_list(o, &params(c, &f.groups, &mut f.seen));
            o.raw(",\"source_files\":");
            if files.is_empty() {
                // the format wants a source: the mzML itself
                o.raw("[{\"id\":\"mzML\",\"name\":").str(name);
                o.raw(",\"location\":\"\",\"parameters\":");
                json_list(o, &[Param::new("MS:1000584", "mzML format", "")]);
                o.raw("}]");
            } else {
                array(o, files, |o, s| {
                    object(o, s, f);
                    o.raw(",\"name\":").str(attr(s, "name"));
                    o.raw(",\"location\":").str(attr(s, "location")).raw("}");
                });
            }
            let contacts: Vec<&El> = d.kids.iter().filter(|k| k.name == "contact").collect();
            o.raw(",\"contacts\":");
            array(o, contacts, |o, c| {
                o.raw("{\"parameters\":");
                json_list(o, &params(c, &f.groups, &mut f.seen));
                o.raw("}");
            });
            o.raw("}");
        })
    }

    /// The data processing lists, each one with this conversion as its last step.
    fn methods(
        &mut self,
        e: &El,
        own: &str,
        used: &mut dyn FnMut(Option<&str>) -> String,
        f: &mut File,
    ) -> String {
        let step = |o: &mut Out, order: usize| {
            o.raw("{\"order\":")
                .int(order as i64)
                .raw(",\"software_id\":")
                .str(own);
            o.raw(",\"parameters\":");
            json_list(o, &[Param::new("", "conversion to mzPeak", "")]);
            o.raw("}");
        };
        let lists = e.items("dataProcessingList");
        self.processing = lists.first().map_or("mzLab", |d| attr(d, "id")).into();
        text_of(|o| {
            if lists.is_empty() {
                o.raw("[{\"id\":\"mzLab\",\"methods\":[");
                step(o, 1);
                o.raw("]}]");
                return;
            }
            array(o, lists, |o, d| {
                o.raw("{\"id\":").str(attr(d, "id")).raw(",\"methods\":[");
                // mzPeak counts the steps from 1; many mzML count them from 0
                let mut steps: Vec<&El> = d.kids.iter().collect();
                steps.retain(|m| m.name == "processingMethod");
                steps.sort_by_key(|m| m.num("order").unwrap_or(0usize));
                for (k, m) in steps.iter().enumerate() {
                    o.raw("{\"order\":").int(k as i64 + 1);
                    o.raw(",\"software_id\":").str(&used(m.attr("softwareRef")));
                    o.raw(",\"parameters\":");
                    json_list(o, &params(m, &f.groups, &mut f.seen));
                    o.raw("},");
                }
                step(o, steps.len() + 1);
                o.raw("]}");
            });
        })
    }

    /// The run; `processing` is the default of its spectra.
    pub fn run(&mut self, r: &El, processing: Option<&str>, f: &mut File) {
        let default = r.attr("defaultInstrumentConfigurationRef");
        f.default_instrument = default
            .and_then(|d| f.instruments.get(d).copied())
            .unwrap_or(0);
        if let Some(p) = processing {
            self.processing = p.into();
        }
        let source = r.attr("defaultSourceFileRef").unwrap_or(&self.source);
        let run = text_of(|o| {
            object(o, r, f);
            o.raw(",\"default_instrument_configuration_id\":")
                .int(f.default_instrument);
            o.raw(",\"default_data_processing_id\":")
                .str(&self.processing);
            o.raw(",\"default_source_file_id\":").str(source);
            o.raw(",\"start_time\":");
            opt(o, attr(r, "startTimeStamp"));
            o.raw("}");
        });
        self.parts.push(("run", run));
    }

    /// The data processing that an entity need not name.
    pub fn processing(&self) -> &str {
        &self.processing
    }

    /// `cv_list`: every vocabulary with a term in the archive.
    pub fn cv_list(&self, seen: &Seen) -> String {
        text_of(|o| {
            array(o, &seen.0, |o, id| {
                let fixed = CVS.iter().find(|c| c[0] == id).map(|c| c.map(String::from));
                let given = self.cvs.iter().find(|c| c[0] == *id).cloned();
                let [_, name, uri, version] = fixed.or(given).unwrap_or_else(|| {
                    let uri = format!("http://purl.obolibrary.org/obo/{}.obo", id.to_lowercase());
                    [id.clone(), id.clone(), uri, String::new()]
                });
                let version = if version.is_empty() {
                    "unknown"
                } else {
                    &version
                };
                o.raw("{\"id\":").str(id).raw(",\"full_name\":").str(&name);
                o.raw(",\"uri\":")
                    .str(&uri)
                    .raw(",\"version\":")
                    .str(version)
                    .raw("}");
            });
        })
    }
}

fn component(o: &mut Out, k: &El, order: i64, f: &mut File) {
    let kind = match k.name.as_str() {
        "source" => "ionsource",
        "analyzer" => "analyzer",
        _ => "detector",
    };
    o.raw("{\"component_type\":\"")
        .raw(kind)
        .raw("\",\"order\":");
    o.int(order).raw(",\"parameters\":");
    json_list(o, &params(k, &f.groups, &mut f.seen));
    o.raw("}");
}
