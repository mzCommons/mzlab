//! The signal data files of an archive (`spectra_data`, `spectra_peaks`, `chromatograms_data`): the array index in the Parquet footer says which column is which array,
//! and the point layout (one row per point) or the chunked layout (one row per chunk of the main axis) gives the arrays of one entity.
//! A row group is decoded whole and kept, so reading the spectra in order costs one decode per row group.
use std::ops::Range;

use mzlab_core::error::Result;
use mzlab_core::json::{self, Value};
use mzlab_core::numpress;
use mzlab_parquet::{Column, ParquetFile};

use super::bad;
use super::container::Part;
use super::nulls;

/// One entry of the array index.
#[derive(Debug, Clone)]
pub struct ArrayDef {
    pub path: String,
    pub array_type: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub transform: Option<String>,
    pub format: String,
}

/// One array of one entity, as numbers (`NaN` never survives: nulls are filled or zero).
#[derive(Debug, Clone)]
pub struct Series {
    pub array_type: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub values: Vec<f64>,
}

enum Cached {
    Point { idx: Vec<i64>, cols: Vec<Vec<f64>> },
    Chunk(Box<ChunkRows>),
}

struct ChunkRows {
    idx: Vec<i64>,
    start: Vec<f64>,
    encoding: Vec<Option<String>>,
    main: Vec<Vec<f64>>,
    numpress: Vec<Vec<u8>>,
    second: Vec<Vec<Vec<f64>>>,
}

pub struct Signal {
    file: ParquetFile<Part>,
    entity: String,
    prefix: String,
    chunked: bool,
    pub defs: Vec<ArrayDef>,
    /// Row groups whose index range holds `k`: `(first, last)` of the index of each, from the statistics or one pass.
    bounds: Vec<(i64, i64)>,
    cache: Option<(usize, Cached)>,
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::str).map(String::from)
}

impl Signal {
    pub fn open(file: ParquetFile<Part>, entity: &str) -> Result<Signal> {
        let key = format!("{entity}_array_index");
        let raw = file
            .kv(&key)
            .ok_or_else(|| bad(format!("the Parquet file has no `{key}` in its footer")))?;
        let v = json::parse(raw.as_bytes()).map_err(|_| bad("the array index is not JSON"))?;
        let prefix = text(&v, "prefix").unwrap_or_else(|| "point".into());
        let defs: Vec<ArrayDef> = v
            .get("entries")
            .map_or(&[][..], Value::arr)
            .iter()
            .map(|e| ArrayDef {
                path: text(e, "path").unwrap_or_default(),
                array_type: text(e, "array_type").unwrap_or_default(),
                data_type: text(e, "data_type").unwrap_or_default(),
                unit: text(e, "unit"),
                transform: text(e, "transform"),
                format: text(e, "buffer_format").unwrap_or_default(),
            })
            .collect();
        if let Some(d) = defs
            .iter()
            .find(|d| d.transform.as_deref() == Some("MS:1003826"))
        {
            return Err(bad(format!("the array {} uses the coordinate grid encoding (MS:1003826), which is not read yet", d.path)));
        }
        let chunked = defs.iter().any(|d| d.format == "chunk_values");
        Ok(Signal {
            file,
            entity: entity.into(),
            prefix,
            chunked,
            defs,
            bounds: Vec::new(),
            cache: None,
        })
    }

    /// The arrays that a reader returns for an entity: the point arrays, or the chunk values and then the other arrays of the chunk.
    fn outputs(&self) -> Vec<&ArrayDef> {
        if !self.chunked {
            return self
                .defs
                .iter()
                .filter(|d| d.format == "point" && !mobility(&d.array_type))
                .collect();
        }
        let main = self.defs.iter().find(|d| d.format == "chunk_values");
        let main_type = main.map(|d| d.array_type.as_str());
        let extra = |d: &&ArrayDef| {
            d.format == "chunk_secondary"
                || (d.format == "chunk_transform" && Some(d.array_type.as_str()) != main_type)
        };
        main.into_iter()
            .chain(
                self.defs
                    .iter()
                    .filter(extra)
                    .filter(|d| !mobility(&d.array_type)),
            )
            .collect()
    }

    /// The arrays of a chunk row besides the main axis: the column and, when the bytes of a numpress transform are in it, the codec.
    fn extras(&self) -> Vec<(String, Option<numpress::Np>)> {
        self.outputs()
            .into_iter()
            .skip(1)
            .map(|d| {
                (
                    d.path.clone(),
                    d.transform
                        .as_deref()
                        .and_then(numpress::of_accession)
                        .map(|c| c.0),
                )
            })
            .collect()
    }

    pub fn kinds(&self) -> Vec<&ArrayDef> {
        self.outputs()
    }

    fn leaf(&self, path: &str) -> Option<usize> {
        let exact = self.file.leaf(path);
        exact.or_else(|| {
            let p = format!("{path}.");
            self.file
                .meta
                .leaves
                .iter()
                .position(|l| l.path.join(".").starts_with(&p))
        })
    }

    fn column(&mut self, g: usize, path: &str) -> Result<Option<Column>> {
        let Some(l) = self.leaf(path) else {
            return Ok(None);
        };
        self.file
            .read_chunk(g, l)
            .map(Some)
            .map_err(|e| super::pq_with(e, path))
    }

    fn index_path(&self) -> String {
        format!("{}.{}_index", self.prefix, self.entity)
    }

    /// First and last index of every row group.
    fn load_bounds(&mut self) -> Result<()> {
        if !self.bounds.is_empty() || self.file.meta.row_groups.is_empty() {
            return Ok(());
        }
        let l = self
            .leaf(&self.index_path())
            .ok_or_else(|| bad("the signal file has no index column"))?;
        for g in 0..self.file.meta.row_groups.len() {
            let st = &self.file.meta.row_groups[g].columns[l].stats;
            let from_stats = match (&st.min, &st.max) {
                (Some(a), Some(b)) if a.len() == 8 && b.len() == 8 => Some((le64(a), le64(b))),
                _ => None,
            };
            let b = match from_stats {
                Some(b) => b,
                None => {
                    let c = self.file.read_chunk(g, l).map_err(super::pq)?;
                    let v: Vec<i64> = c.ints().map_err(super::pq)?.into_iter().flatten().collect();
                    (
                        v.first().copied().unwrap_or(0),
                        v.last().copied().unwrap_or(-1),
                    )
                }
            };
            self.bounds.push(b);
        }
        Ok(())
    }

    /// The arrays of entity `k` (empty when it has no rows). `model` is the spacing model of the entity for null marking.
    pub fn read(&mut self, k: u64, model: &[f64]) -> Result<Vec<Series>> {
        self.load_bounds()?;
        let k = k as i64;
        let mut groups: Vec<usize> = (0..self.bounds.len())
            .filter(|g| self.bounds[*g].0 <= k && k <= self.bounds[*g].1)
            .collect();
        groups.dedup();
        let mut parts: Vec<Vec<Vec<f64>>> = Vec::new();
        for g in groups {
            let part = if self.chunked {
                self.chunk_rows(g, k)?
            } else {
                self.point_rows(g, k)?
            };
            if !part.is_empty() {
                parts.push(part);
            }
        }
        self.finish(parts, model)
    }

    fn finish(&self, parts: Vec<Vec<Vec<f64>>>, model: &[f64]) -> Result<Vec<Series>> {
        let outs = self.outputs();
        let mut series: Vec<Series> = outs
            .iter()
            .map(|d| Series {
                array_type: d.array_type.clone(),
                data_type: d.data_type.clone(),
                unit: d.unit.clone(),
                values: Vec::new(),
            })
            .collect();
        for part in parts {
            for (s, v) in series.iter_mut().zip(part) {
                s.values.extend(v);
            }
        }
        // the sorting-rank-1 array is the axis whose nulls are filled; the nulls of the other arrays are zeros (the intensity next to a null coordinate)
        let axis = outs
            .iter()
            .position(|d| d.transform.as_deref() == Some("MS:1003902"));
        if let Some(a) = axis {
            nulls::fill(&mut series[a].values, model)
                .map_err(|e| bad(format!("null marking of {}: {e}", outs[a].path)))?;
        }
        series.iter_mut().for_each(|s| {
            s.values.iter_mut().for_each(|v| {
                if v.is_nan() {
                    *v = 0.0
                }
            })
        });
        sort_by_mz(&mut series);
        if self.defs.iter().any(|d| mobility(&d.array_type)) {
            merge_equal_mz(&mut series);
        }
        Ok(series)
    }

    fn point_rows(&mut self, g: usize, k: i64) -> Result<Vec<Vec<f64>>> {
        if !matches!(&self.cache, Some((cg, Cached::Point { .. })) if *cg == g) {
            let ip = self.index_path();
            let idx: Vec<i64> = self
                .column(g, &ip)?
                .ok_or_else(|| bad("the signal file has no index column"))?
                .ints()
                .map_err(super::pq)?
                .into_iter()
                .map(|v| v.unwrap_or(-1))
                .collect();
            let paths: Vec<String> = self.outputs().iter().map(|d| d.path.clone()).collect();
            let mut cols = Vec::with_capacity(paths.len());
            for p in paths {
                let c = self.column(g, &p)?.ok_or_else(|| {
                    bad(format!(
                        "the column {p} of the array index is not in the file"
                    ))
                })?;
                cols.push(c.dense_f64().map_err(super::pq)?);
            }
            self.cache = Some((g, Cached::Point { idx, cols }));
        }
        let Some((_, Cached::Point { idx, cols })) = &self.cache else {
            return Ok(Vec::new());
        };
        let (a, b) = (
            idx.partition_point(|v| *v < k),
            idx.partition_point(|v| *v <= k),
        );
        Ok(cols
            .iter()
            .map(|c| c.get(a..b).unwrap_or(&[]).to_vec())
            .collect())
    }

    fn chunk_rows(&mut self, g: usize, k: i64) -> Result<Vec<Vec<f64>>> {
        if !matches!(&self.cache, Some((cg, Cached::Chunk(_))) if *cg == g) {
            let rows = self.read_chunks(g)?;
            self.cache = Some((g, Cached::Chunk(Box::new(rows))));
        }
        let Some((_, Cached::Chunk(c))) = &self.cache else {
            return Ok(Vec::new());
        };
        let (a, b) = (
            c.idx.partition_point(|v| *v < k),
            c.idx.partition_point(|v| *v <= k),
        );
        let mut main: Vec<f64> = Vec::new();
        let n_sec = c.second.first().map_or(0, Vec::len);
        let mut sec: Vec<Vec<f64>> = vec![Vec::new(); n_sec];
        for r in a..b {
            let delta = c.encoding[r].as_deref() == Some("MS:1003089");
            let linear = c.encoding[r].as_deref() == Some("MS:1002312");
            if linear && !c.numpress[r].is_empty() {
                main.extend(numpress::decode(numpress::Np::Linear, &c.numpress[r], 0)?);
            } else {
                main.extend(nulls::decode_chunk(&c.main[r], c.start[r], delta));
            }
            for (s, v) in sec.iter_mut().zip(&c.second[r]) {
                s.extend(v);
            }
        }
        let mut out = vec![main];
        out.extend(sec);
        Ok(out)
    }

    /// Every chunk row of a row group.
    fn read_chunks(&mut self, g: usize) -> Result<ChunkRows> {
        let ip = self.index_path();
        let idx: Vec<i64> = self
            .column(g, &ip)?
            .ok_or_else(|| bad("the signal file has no index column"))?
            .ints()
            .map_err(super::pq)?
            .into_iter()
            .map(|v| v.unwrap_or(-1))
            .collect();
        let by = |f: &str| {
            self.defs
                .iter()
                .find(|d| d.format == f)
                .map(|d| d.path.clone())
        };
        let (start_p, enc_p, main_p) =
            (by("chunk_start"), by("chunk_encoding"), by("chunk_values"));
        let (Some(start_p), Some(main_p)) = (start_p, main_p) else {
            return Err(bad(
                "the chunked layout lacks its chunk_start or chunk_values column",
            ));
        };
        let start = self
            .column(g, &start_p)?
            .map(|c| c.dense_f64())
            .transpose()
            .map_err(super::pq)?
            .unwrap_or_default();
        let encoding = match enc_p {
            Some(p) => self
                .column(g, &p)?
                .map_or_else(|| vec![None; idx.len()], |c| texts(&c)),
            None => vec![None; idx.len()],
        };
        let main = self.lists(g, &main_p)?;
        let main_type = self
            .defs
            .iter()
            .find(|d| d.format == "chunk_values")
            .map(|d| d.array_type.clone());
        let np_path = self
            .defs
            .iter()
            .find(|d| {
                d.format == "chunk_transform"
                    && Some(&d.array_type) == main_type.as_ref()
                    && d.transform.as_deref() == Some("MS:1002312")
            })
            .map(|d| d.path.clone());
        let numpress = match np_path {
            Some(p) => self
                .lists(g, &p)?
                .into_iter()
                .map(|v| v.into_iter().map(|x| x as u8).collect())
                .collect(),
            None => vec![Vec::new(); idx.len()],
        };
        let mut second: Vec<Vec<Vec<f64>>> = vec![Vec::new(); idx.len()];
        for (p, np) in self.extras() {
            for (row, v) in self.lists(g, &p)?.into_iter().enumerate() {
                let v = match np {
                    Some(c) if !v.is_empty() => {
                        numpress::decode(c, &v.iter().map(|x| *x as u8).collect::<Vec<u8>>(), 0)?
                    }
                    Some(_) => Vec::new(),
                    None => v,
                };
                if let Some(r) = second.get_mut(row) {
                    r.push(v);
                }
            }
        }
        // a damaged file may give a column fewer rows than the index: every per-row vector is as long as the index
        let n = idx.len();
        let mut start = start;
        start.resize(n, f64::NAN);
        let (mut encoding, mut main, mut numpress) = (encoding, main, numpress);
        encoding.resize(n, None);
        main.resize(n, Vec::new());
        numpress.resize(n, Vec::new());
        Ok(ChunkRows {
            idx,
            start,
            encoding,
            main,
            numpress,
            second,
        })
    }

    /// The list column `path` of a row group: one vector of numbers per row (`NaN` for a null element).
    fn lists(&mut self, g: usize, path: &str) -> Result<Vec<Vec<f64>>> {
        let Some(c) = self.column(g, path)? else {
            return Ok(Vec::new());
        };
        let (spans, v): (Vec<Range<usize>>, Vec<f64>) =
            (c.row_spans(), c.dense_f64().map_err(super::pq)?);
        Ok(spans
            .into_iter()
            .map(|r| v.get(r).unwrap_or(&[]).to_vec())
            .collect())
    }
}

/// A spectrum that is ordered by ion mobility first (a frame) has m/z that go up and down: all its arrays are put in m/z order (stable), as the readers of the other formats do.
fn sort_by_mz(series: &mut [Series]) {
    let Some(m) = series.iter().position(|s| s.array_type == "MS:1000514") else {
        return;
    };
    if series[m].values.windows(2).all(|w| w[0] <= w[1]) {
        return;
    }
    let mut order: Vec<usize> = (0..series[m].values.len()).collect();
    let key = series[m].values.clone();
    order.sort_by(|a, b| key[*a].total_cmp(&key[*b]));
    for s in series.iter_mut() {
        if s.values.len() == order.len() {
            s.values = order.iter().map(|i| s.values[*i]).collect();
        }
    }
}

/// The arrays of ion mobility (raw, mean, deconvoluted, inverse reduced, drift time): mzLab has no mobility per point, so a frame is read as one spectrum.
fn mobility(array_type: &str) -> bool {
    matches!(
        array_type,
        "MS:1002893"
            | "MS:1003007"
            | "MS:1002816"
            | "MS:1003154"
            | "MS:1003008"
            | "MS:1003006"
            | "MS:1003155"
            | "MS:1003153"
            | "MS:1002477"
            | "MS:1003156"
    )
}

/// The points of one m/z (the same ion seen at several mobilities) become one: intensities add up, any other array keeps its first value.
fn merge_equal_mz(series: &mut [Series]) {
    let Some(m) = series.iter().position(|s| s.array_type == "MS:1000514") else {
        return;
    };
    let n = series[m].values.len();
    if n < 2 || series.iter().any(|s| s.values.len() != n) {
        return;
    }
    let keep: Vec<usize> = (0..n)
        .filter(|i| *i == 0 || series[m].values[*i] != series[m].values[i - 1])
        .collect();
    if keep.len() == n {
        return;
    }
    for s in series.iter_mut() {
        let sum = s.array_type == "MS:1000515";
        let mut out = Vec::with_capacity(keep.len());
        for (j, &a) in keep.iter().enumerate() {
            let b = keep.get(j + 1).copied().unwrap_or(n);
            out.push(if sum {
                s.values[a..b].iter().sum()
            } else {
                s.values[a]
            });
        }
        s.values = out;
    }
}

fn le64(b: &[u8]) -> i64 {
    i64::from_le_bytes(b.try_into().unwrap_or([0; 8]))
}

fn texts(c: &Column) -> Vec<Option<String>> {
    match &c.values {
        mzlab_parquet::Values::Bytes(b) => {
            let v: Vec<String> = (0..b.len())
                .map(|i| String::from_utf8_lossy(b.get(i)).into_owned())
                .collect();
            c.spread(&v)
        }
        _ => vec![None; c.entries],
    }
}
