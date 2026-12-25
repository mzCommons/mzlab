//! Opening a `Library`: the header, the section table and the directories, each checked before use.

use super::*;

/// The fixed header, with its checksum and its counts within the limits of the format.
fn read_header<S: Source>(src: &S) -> Result<Header> {
    if src.len() < HEADER_LEN as u64 {
        return Err(Error::corrupt("truncated"));
    }
    let mut h = [0u8; HEADER_LEN];
    src.read_at(0, &mut h)?;
    if h[0..4] != MAGIC {
        return Err(Error::new("lib.err.archive"));
    }
    let version = le_u16(&h, 4);
    let min_reader = le_u16(&h, 6);
    if min_reader > VERSION {
        return Err(Error::version(version, min_reader));
    }
    if crc32c(&h[..32]) != le_u32(&h, 32) {
        return Err(Error::corrupt("header"));
    }
    let header = Header {
        version,
        min_reader,
        n_spectra: le_u32(&h, 8),
        n_sections: le_u32(&h, 12),
        n_peaks: le_u64(&h, 16),
        flags: le_u32(&h, 24),
    };
    if header.n_sections == 0
        || header.n_sections > MAX_SECTIONS
        || header.n_spectra == 0
        || header.n_spectra > MAX_SPECTRA
    {
        return Err(Error::corrupt("header"));
    }
    Ok(header)
}

/// Every chunk starts at the record its place says, and the chunks of the spectra table are whole records stored raw.
fn check_directories(
    table: &Chunked,
    peaks: &Chunked,
    meta: &Chunked,
    rec_len: usize,
) -> Result<()> {
    for (c, per) in [
        (table, RECORDS_PER_TABLE_CHUNK),
        (peaks, SPECTRA_PER_PEAK_CHUNK),
        (meta, RECORDS_PER_META_CHUNK),
    ] {
        for (i, e) in c.entries.iter().enumerate() {
            if Some(e.first) != to_u32(i)?.checked_mul(per) {
                return Err(Error::corrupt("directory"));
            }
        }
    }
    if table.entries.iter().any(|e| {
        e.method != METHOD_RAW || e.stored != e.raw || !(e.raw as usize).is_multiple_of(rec_len)
    }) {
        return Err(Error::corrupt("directory"));
    }
    Ok(())
}

impl<S: Source> Library<S> {
    pub fn open(src: S, cache_bytes: usize) -> Result<Self> {
        let header = read_header(&src)?;
        let (version, flen) = (header.version, src.len());
        let table_len = HEADER_LEN as u64 + header.n_sections as u64 * SECTION_ENTRY_LEN as u64;
        let reserved = head_reserved(version);
        if table_len + 4 > reserved.min(flen) {
            return Err(Error::corrupt("header"));
        }
        let head = read_vec(&src, 0, table_len + 4)?;
        let tl = to_usize(table_len)?;
        if !head
            .get(..tl)
            .is_some_and(|h| crc32c(h) == le_u32(&head, tl))
        {
            return Err(Error::corrupt("sections"));
        }
        let secs = read_section_table(&head, header.n_sections, flen, reserved)?;
        let n = header.n_spectra;
        let rec_len = spec_rec_len(version);
        let table = read_chunked(
            &src,
            section(&secs, SEC_SPECTRA)?,
            n.div_ceil(RECORDS_PER_TABLE_CHUNK),
            MAX_TABLE_RAW,
        )?;
        let peaks = read_chunked(
            &src,
            section(&secs, SEC_PEAKS)?,
            n.div_ceil(SPECTRA_PER_PEAK_CHUNK),
            MAX_PEAKS_RAW,
        )?;
        let meta = read_chunked(
            &src,
            section(&secs, SEC_META)?,
            n.div_ceil(RECORDS_PER_META_CHUNK),
            MAX_META_RAW,
        )?;
        // both Flash sections or neither (a slim file)
        let (frag, nl, indexed) = match (find_section(&secs, SEC_FRAG), find_section(&secs, SEC_NL))
        {
            (Some(f), Some(n)) => (read_index_dir(&src, f)?, read_index_dir(&src, n)?, true),
            (None, None) => (IndexDir::default(), IndexDir::default(), false),
            _ => return Err(Error::corrupt("section")),
        };
        check_directories(&table, &peaks, &meta, rec_len)?;
        let (info, inchi_at) = read_v2_parts(&src, &secs, n)?;
        Ok(Library {
            src,
            header,
            table,
            peaks,
            meta,
            frag,
            nl,
            indexed,
            secs,
            rec_len,
            info,
            inchi_at,
            inchi: std::cell::OnceCell::new(),
            fingerprint: sha256(&[&head]),
            cache: RefCell::new(Cache::new(cache_bytes)),
            verified: RefCell::new(std::collections::HashSet::new()),
            recent: RefCell::new([None, None, None]),
            light: std::cell::OnceCell::new(),
            meta_offs: RefCell::new(HashMap::new()),
            block_reads: std::cell::Cell::new(0),
        })
    }
}
