//! What a flex sample says about itself outside its spectra: the parameters of the first spectrum become `method/1` and the header of the mzML.
//! User, paths and the names of the computer are marked `identity`.

use super::listing::Row;
use super::params::Params;
use mzlab_core::method::{self, obj, text, Source, SrcFile, V};
use mzlab_core::method_fields::Field;
use mzlab_core::mzmlwrite::Header;

const ORIGIN: &str = "bruker:flex:first spectrum";

pub struct FlexHeader {
    fields: Vec<Field>,
    warnings: Vec<String>,
    model: Option<String>,
    serial: Option<String>,
    software: Option<(String, Option<String>)>,
    created: Option<String>,
    user: Option<String>,
}

impl FlexHeader {
    /// `p`: the parameters of the first of `rows`.
    pub fn new(p: &Params, rows: &[Row]) -> FlexHeader {
        let own = |v: Option<&str>| v.map(str::to_string);
        let field = |(name, value): (&str, &str)| {
            let f = Field::new(ORIGIN, name, value);
            match name {
                "OpId" => f.map("operator.user").id(),
                "OWNER" | "INSTRUM" | "InstrID" | "PATH" | "TgIDS" | "ID_raw" => f.id(),
                // the methods and the geometry files are named with their path
                _ if value.contains(":\\") || value.contains("\\\\") => f.id(),
                _ => f,
            }
        };
        let mut fields: Vec<Field> = p.scalars().map(field).collect();
        let mut rules: Vec<&str> = rows.iter().map(|r| r.calibration.name()).collect();
        rules.sort_unstable();
        rules.dedup();
        let calibration = Field::new("bruker:flex", "m/z calibration", rules.join(", "));
        fields.insert(0, calibration);
        let mut warnings = Vec::new();
        let mut warn = |name: &str, values: Vec<&String>, then: &str| {
            let mut v: Vec<&str> = values.into_iter().map(String::as_str).collect();
            v.sort_unstable();
            v.dedup();
            if !v.is_empty() {
                warnings.push(format!("{name} {} is not known: {then}", v.join(", ")));
            }
        };
        let kinds = rows
            .iter()
            .filter_map(|r| r.calibration.unknown_kind.as_ref());
        warn(
            "calibrator",
            kinds.collect(),
            "the m/z come from ML1, ML2 and ML3",
        );
        let types = rows.iter().filter_map(|r| r.unknown_type.as_ref());
        warn("SPType", types.collect(), "the spectra are read as MS1");
        FlexHeader {
            fields,
            warnings,
            // the only number of `InstTyp` seen beside its name
            model: (p.text("InstTyp") == Some("2")).then(|| "ultraflex TOF/TOF".to_string()),
            serial: own(p.text("InstrID")),
            software: p.text("FCVer").map(|v| match v.split_once(' ') {
                Some((n, version)) => (n.to_string(), own(Some(version))),
                None => (v.to_string(), None),
            }),
            created: rows.first().and_then(|r| r.date.clone()),
            user: own(p.text("OpId")),
        }
    }

    /// The `method/1` document.
    pub fn document(&self, sample: &str, files: Vec<SrcFile>) -> String {
        let src = Source {
            format: "bruker-flex",
            files,
            sample: None,
        };
        let s = |t: &Option<String>| t.as_deref().and_then(text);
        let software = self
            .software
            .as_ref()
            .and_then(|(n, v)| obj(vec![("name", text(n)), ("version", s(v))]));
        let warning = |place: &String| {
            obj(vec![
                ("key", Some(V::s("meta.missing"))),
                ("place", text(place)),
            ])
        };
        let doc = obj(vec![
            ("schema", Some(V::s(method::SCHEMA))),
            ("origin", method::origin(&src, self.created.as_deref())),
            ("sample", obj(vec![("name", text(sample))])),
            (
                "instrument",
                obj(vec![
                    ("manufacturer", text("Bruker")),
                    ("model", s(&self.model)),
                    ("series", s(&self.serial)),
                    ("software", software.map(|x| V::Arr(vec![x]))),
                ]),
            ),
            ("operator", obj(vec![("user", s(&self.user))])),
            (
                "fields",
                Some(V::Arr(self.fields.iter().filter_map(Field::json).collect())),
            ),
            (
                "warnings",
                Some(V::Arr(self.warnings.iter().filter_map(warning).collect())),
            ),
        ]);
        doc.map_or_else(String::new, |d| d.json())
    }

    pub fn mzml(&self, sample: &str, files: Vec<SrcFile>) -> Header {
        let series = "Bruker Daltonics flex series";
        let part = |(a, b, c): (&str, &str, &str)| (a.to_string(), b.to_string(), c.to_string());
        let mut h = Header {
            run: sample.to_string(),
            software: ("mzLab".into(), env!("CARGO_PKG_VERSION").into()),
            instrument: Some((
                "MS:1001534".into(),
                self.model
                    .as_ref()
                    .map_or(series.into(), |m| format!("{series}: {m}")),
            )),
            serial: self.serial.clone(),
            acquired: self.created.clone(),
            sources: files.iter().map(|f| f.name.clone()).collect(),
            source_sha1: files.iter().filter_map(|f| f.sha1.clone()).collect(),
            source_cv: vec![
                ("MS:1000825".into(), "Bruker FID format".into()),
                ("MS:1000773".into(), "Bruker FID nativeID format".into()),
            ],
            components: [
                (
                    "source",
                    "MS:1000075",
                    "matrix-assisted laser desorption ionization",
                ),
                ("analyzer", "MS:1000084", "time-of-flight"),
                ("detector", "MS:1000114", "microchannel plate detector"),
                ("detector", "MS:1000116", "photomultiplier"),
            ]
            .map(part)
            .into(),
            ..Header::default()
        };
        if let Some((n, v)) = &self.software {
            let version = v.clone().unwrap_or_default();
            let (term, name) = match n.eq_ignore_ascii_case("flexControl") {
                true => ("MS:1000540", "FlexControl"),
                false => ("MS:1000692", n.as_str()),
            };
            h.extra_software.push((term.into(), name.into(), version));
        }
        h.run_params
            .push((method::USERPARAM.to_string(), self.document(sample, files)));
        h
    }
}
