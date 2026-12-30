//! The end of a build: the spectra read back in (polarity, precursor) order, written as peak and metadata blocks, then the directories, the
//! spectra table, the index sections and last the header.

use super::*;

/// Batch threshold (bytes) per index bucket before flushing to `ExtentStore`.
const BUCKET_BATCH: usize = 4096;

/// The blocks of the sorted pass: the open ones, the directories of those already written and the counts.
#[derive(Default)]
struct Blocks {
    n: u32,
    /// End of what is written in the output file.
    cursor: u64,
    peak_dir: Vec<ChunkEntry>,
    meta_dir: Vec<ChunkEntry>,
    table_dir: Vec<ChunkEntry>,
    pk_delta: Vec<u32>,
    pk_it: Vec<u16>,
    pk_first: u32,
    meta_raw: Vec<u8>,
    meta_first: u32,
    meta_bytes: u64,
    n_peaks: u64,
    pos: u32,
    neg: u32,
    // reused from one spectrum to the next
    mzq: Vec<u32>,
    raw_it: Vec<f64>,
    weighted: Vec<f64>,
    frag_buf: Vec<Vec<u8>>,
    nl_buf: Vec<Vec<u8>>,
}

/// A block of `raw` bytes stored as `stored`; `offset` counts from the start of its section.
fn block(offset: u64, first: u32, raw: usize, method: u8, stored: &[u8]) -> ChunkEntry {
    ChunkEntry {
        offset,
        first_prec: 0.0,
        stored: stored.len() as u32,
        raw: raw as u32,
        first,
        crc: crc32c(stored),
        method,
        first_pol_key: 0,
    }
}

impl Blocks {
    /// Spectrum `i` of the sorted pass, from its record: prec f64 | pol | licence | flags u16 | orig u32 | rt f32 | ri f32 | inchikey14 u64 | n u16 |
    /// n x (mz u32, it u16) | 10 x (varint len, bytes).
    fn add<T: Scratch>(
        &mut self,
        store: &mut ExtentStore<T>,
        i: u32,
        rec: &[u8],
        slim: bool,
    ) -> Result<()> {
        let n_pk = le_u16(rec, 32) as usize;
        let peaks_at = 34;
        let prec = le_f64(rec, 0);
        let pol = rec[8] as i8;
        if pol > 0 {
            self.pos += 1;
        } else if pol < 0 {
            self.neg += 1;
        }
        if i.is_multiple_of(RECORDS_PER_TABLE_CHUNK) {
            self.table_dir.push(ChunkEntry {
                offset: 0,
                first_prec: prec,
                stored: 0,
                raw: 0,
                first: i,
                crc: 0,
                method: METHOD_RAW,
                first_pol_key: pol_key(pol),
            });
        }
        if i.is_multiple_of(SPECTRA_PER_PEAK_CHUNK) {
            self.pk_first = i;
        }
        if i.is_multiple_of(RECORDS_PER_META_CHUNK) {
            self.meta_first = i;
        }
        let first_peak = u32::try_from(self.n_peaks).map_err(|_| Error::too_large("peaks"))?;
        let mut prev = 0u32;
        self.mzq.clear();
        self.raw_it.clear();
        for j in 0..n_pk {
            let mq = le_u32(rec, peaks_at + j * 6);
            let iq = le_u16(rec, peaks_at + j * 6 + 4);
            self.pk_delta.push(mq - prev);
            prev = mq;
            self.pk_it.push(iq);
            self.mzq.push(mq);
            self.raw_it.push(iq as f64 / INT_MAX);
        }
        self.n_peaks += n_pk as u64;
        // weighted intensities for the index, from the stored (quantised) values
        weighted_into(&self.raw_it, &mut self.weighted);
        let scale = self.weighted.iter().fold(0.0f64, |a, x| a.max(*x)) as f32;
        let row = SpecRec {
            prec,
            first_peak,
            n_peaks: n_pk as u16,
            pol,
            licence: rec[9],
            flags: le_u16(rec, 10),
            orig: le_u32(rec, 12),
            scale,
            rt: le_f32(rec, 16),
            ri: le_f32(rec, 20),
        };
        store.append(S_TABLE, &row.to_bytes())?;
        store.append(S_IK, &rec[24..32])?;
        if !slim {
            self.index(store, i, prec, scale)?;
        }
        self.meta_raw.extend_from_slice(&rec[peaks_at + n_pk * 6..]);
        Ok(())
    }

    /// The index entries of the peaks just read: each fragment, and its neutral loss from the precursor.
    fn index<T: Scratch>(
        &mut self,
        store: &mut ExtentStore<T>,
        i: u32,
        prec: f64,
        scale: f32,
    ) -> Result<()> {
        if self.frag_buf.is_empty() {
            self.frag_buf.resize_with(BUCKETS, Vec::new);
            self.nl_buf.resize_with(BUCKETS, Vec::new);
        }
        let bucket = |q: u32| ((q / BUCKET_WIDTH) as usize).min(BUCKETS - 1);
        // neutral loss in units of 1e-5 Da, from the rounded precursor: the reader recovers the fragment as `precursor_q - loss`
        let pq = quant_mz(prec);
        for (&mq, &w) in self.mzq.iter().zip(&self.weighted) {
            let q = ((w / scale as f64) * INT_MAX).round().clamp(1.0, INT_MAX) as u16;
            let fb = bucket(mq);
            let fbuf = &mut self.frag_buf[fb];
            fbuf.extend_from_slice(&entry_bytes(mq, i, q));
            if fbuf.len() >= BUCKET_BATCH {
                store.append(S_FRAG + fb, fbuf)?;
                fbuf.clear();
            }
            if pq > mq {
                let nq = pq - mq;
                let nb = bucket(nq);
                let nbuf = &mut self.nl_buf[nb];
                nbuf.extend_from_slice(&entry_bytes(nq, i, q));
                if nbuf.len() >= BUCKET_BATCH {
                    store.append(S_NL + nb, nbuf)?;
                    nbuf.clear();
                }
            }
        }
        Ok(())
    }

    fn flush_buckets<T: Scratch>(&mut self, store: &mut ExtentStore<T>) -> Result<()> {
        for (base, bufs) in [
            (S_FRAG, std::mem::take(&mut self.frag_buf)),
            (S_NL, std::mem::take(&mut self.nl_buf)),
        ] {
            for (b, buf) in bufs.into_iter().enumerate() {
                if !buf.is_empty() {
                    store.append(base + b, &buf)?;
                }
            }
        }
        Ok(())
    }

    /// Writes the open blocks that spectrum `i` fills, or the last ones.
    fn flush<T: Scratch, K: Sink>(
        &mut self,
        store: &mut ExtentStore<T>,
        out: &mut K,
        i: u32,
    ) -> Result<()> {
        let last = i + 1 == self.n;
        if last || (i + 1).is_multiple_of(SPECTRA_PER_PEAK_CHUNK) {
            let raw = shuffle_peaks(&self.pk_delta, &self.pk_it);
            let (method, stored) = compress(&raw);
            out.write_at(self.cursor, &stored)?;
            let at = self.cursor - HEAD_RESERVED;
            self.peak_dir
                .push(block(at, self.pk_first, raw.len(), method, &stored));
            self.cursor = align8(self.cursor + stored.len() as u64);
            self.pk_delta.clear();
            self.pk_it.clear();
        }
        if last || (i + 1).is_multiple_of(RECORDS_PER_META_CHUNK) {
            let (method, stored) = compress(&self.meta_raw);
            self.meta_dir.push(block(
                self.meta_bytes,
                self.meta_first,
                self.meta_raw.len(),
                method,
                &stored,
            ));
            store.append(S_META, &stored)?;
            let end = self.meta_bytes + stored.len() as u64;
            self.meta_bytes = align8(end);
            // padding to the next multiple of 8: at most 7 zero bytes
            store.append(S_META, &[0u8; 8][..(self.meta_bytes - end) as usize])?;
            self.meta_raw.clear();
        }
        Ok(())
    }
}

/// Writes the directory of a section and gives its line of the section table.
fn directory<K: Sink>(
    out: &mut K,
    kind: u32,
    dir: &[ChunkEntry],
    offset: u64,
    end: u64,
) -> Result<SectionEntry> {
    let dir = chunk_dir_bytes(dir);
    out.write_at(offset, &dir)?;
    Ok(SectionEntry {
        kind,
        offset,
        length: end - offset,
        dir_len: dir.len() as u32,
        crc: crc32c(&dir),
    })
}

impl<T: Scratch> Builder<T> {
    /// The keys in the order of the library: polarity, precursor, arrival.
    fn sorted_keys(&mut self) -> Result<Vec<Key>> {
        {
            // the merge sort needs a second buffer: make sure it will fit before starting (a refusal, not a dead instance)
            let mut probe: Vec<Key> = Vec::new();
            probe
                .try_reserve_exact(self.keys.len())
                .map_err(|_| Error::memory_budget())?;
        }
        let mut keys = std::mem::take(&mut self.keys);
        sortc::by(&mut keys, |a, b| {
            a.pol_key
                .cmp(&b.pol_key)
                .then(a.prec.total_cmp(&b.prec))
                .then(a.orig.cmp(&b.orig))
        });
        Ok(keys)
    }

    /// The sorted pass: every spectrum into its blocks.
    fn blocks<K: Sink>(&mut self, out: &mut K) -> Result<Blocks> {
        let keys = self.sorted_keys()?;
        let n = keys.len() as u32;
        // the peak section starts with its directory, written at the end
        let dir_len = chunk_dir_len(n.div_ceil(SPECTRA_PER_PEAK_CHUNK));
        let mut blocks = Blocks {
            n,
            cursor: align8(HEAD_RESERVED + dir_len),
            ..Default::default()
        };
        // the records of a library that fits stay in memory for the sorted pass: one scratch read per record is a JavaScript call each in the browser
        let recs = self.store.load_stream(S_REC, REC_IN_MEMORY)?;
        let mut buf: Vec<u8> = Vec::new();
        for (i, k) in keys.iter().enumerate() {
            buf.clear();
            buf.try_reserve(k.len as usize)
                .map_err(|_| Error::memory_budget())?;
            buf.resize(k.len as usize, 0);
            match &recs {
                Some(all) => buf.copy_from_slice(
                    all.get(k.off as usize..k.off as usize + k.len as usize)
                        .ok_or_else(|| Error::corrupt("scratch"))?,
                ),
                None => self.store.read_at(S_REC, k.off as u64, &mut buf)?,
            }
            blocks.add(&mut self.store, i as u32, &buf, self.opts.slim)?;
            blocks.flush(&mut self.store, out, i as u32)?;
        }
        blocks.flush_buckets(&mut self.store)?;
        Ok(blocks)
    }

    /// The metadata section from `at`: directory, then the blocks copied from the scratch stream.
    fn write_meta<K: Sink>(
        &self,
        out: &mut K,
        dir: &mut [ChunkEntry],
        at: u64,
    ) -> Result<SectionEntry> {
        let data = align8(at + chunk_dir_len(dir.len() as u32));
        for d in dir.iter_mut() {
            d.offset += data - at;
        }
        copy_stream(&self.store, S_META, out, data)?;
        directory(out, SEC_META, dir, at, data + self.store.len(S_META))
    }

    /// The table of the `n` spectra from `at`.
    fn write_table<K: Sink>(
        &self,
        out: &mut K,
        dir: &mut [ChunkEntry],
        at: u64,
        n: u32,
    ) -> Result<SectionEntry> {
        let data = align8(at + chunk_dir_len(dir.len() as u32));
        copy_stream(&self.store, S_TABLE, out, data)?;
        let mut buf = crate::util::zeroed(SPEC_REC_LEN * RECORDS_PER_TABLE_CHUNK as usize)?;
        for (c, d) in dir.iter_mut().enumerate() {
            let first = c as u64 * RECORDS_PER_TABLE_CHUNK as u64;
            let cnt = (n as u64 - first).min(RECORDS_PER_TABLE_CHUNK as u64) as usize;
            let bytes = cnt * SPEC_REC_LEN;
            self.store
                .read_at(S_TABLE, first * SPEC_REC_LEN as u64, &mut buf[..bytes])?;
            d.offset = data - at + first * SPEC_REC_LEN as u64;
            d.stored = bytes as u32;
            d.raw = bytes as u32;
            d.crc = crc32c(&buf[..bytes]);
        }
        directory(out, SEC_SPECTRA, dir, at, data + self.store.len(S_TABLE))
    }

    /// Writes the library. Consumes the builder; the scratch space can be dropped afterwards.
    pub fn finish<K: Sink>(mut self, out: &mut K) -> Result<BuildInfo> {
        if self.keys.is_empty() {
            return Err(Error::new("lib.err.noSpectrum").with("dropped", self.emptied));
        }
        self.store.flush_all()?;
        let mut b = self.blocks(out)?;
        self.store.flush_all()?;
        let peaks = directory(out, SEC_PEAKS, &b.peak_dir, HEAD_RESERVED, b.cursor)?;
        let meta = self.write_meta(out, &mut b.meta_dir, b.cursor)?;
        let table_at = align8(meta.offset + meta.length);
        let table = self.write_table(out, &mut b.table_dir, table_at, b.n)?;
        let mut cursor = table.offset + table.length;
        let mut sections = vec![peaks, meta, table];
        cursor = self.write_extras(out, &mut sections, cursor)?;
        // the Flash indexes last, so that a slim file only lacks its tail: fragments, then neutral losses (`complete_index` adds them in the same place)
        if !self.opts.slim {
            cursor = write_index_sections(&self.store, out, &mut sections, cursor)?;
        }
        let (version, min_reader) = if self.opts.slim {
            (SLIM_VERSION, SLIM_VERSION)
        } else {
            (FULL_VERSION, MIN_READER)
        };
        let hdr = Header {
            version,
            min_reader,
            n_spectra: b.n,
            n_sections: sections.len() as u32,
            n_peaks: b.n_peaks,
            flags: 0,
        };
        let mut head = hdr.to_bytes().to_vec();
        for s in &sections {
            head.extend_from_slice(&s.to_bytes());
        }
        let c = crc32c(&head);
        head.extend_from_slice(&c.to_le_bytes());
        if head.len() as u64 > HEAD_RESERVED {
            return Err(Error::too_large("sections"));
        }
        out.write_at(0, &head)?;
        Ok(BuildInfo {
            n_spectra: b.n,
            n_peaks: b.n_peaks,
            bytes: cursor,
            emptied: self.emptied,
            pos: b.pos,
            neg: b.neg,
        })
    }
}
