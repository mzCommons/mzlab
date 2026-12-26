//! A small OLE2 container writer for the synthetic files of the tests: 512-byte sectors, the mini-stream cutoff at 0 (every stream is a regular chain), a directory that is a chain of
//! siblings per storage. Streams are named by a path (`"Storage/Stream"`); the storages are made as needed.
#![allow(dead_code)]

const END: u32 = 0xFFFF_FFFE;
const FREE: u32 = 0xFFFF_FFFF;
const FATSECT: u32 = 0xFFFF_FFFD;
const MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

fn put(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

struct Entry {
    name: String,
    kind: u8,
    parent: usize,
    start: u32,
    dim: u32,
    child: u32,
    right: u32,
}

fn entry(v: &Entry) -> Vec<u8> {
    let mut e = vec![0u8; 128];
    let u: Vec<u8> = v
        .name
        .encode_utf16()
        .flat_map(|c| c.to_le_bytes())
        .collect();
    e[..u.len()].copy_from_slice(&u);
    e[0x40..0x42].copy_from_slice(&(u.len() as u16 + 2).to_le_bytes());
    e[0x42] = v.kind;
    put(&mut e, 0x44, FREE);
    put(&mut e, 0x48, v.right);
    put(&mut e, 0x4C, v.child);
    put(&mut e, 0x74, v.start);
    put(&mut e, 0x78, v.dim);
    e
}

/// The 512-byte header: `nf` FAT sectors from sector 0, the directory at `dir0`, the mini-stream cutoff at 0.
fn scan_header(nf: usize, dir0: usize) -> Vec<u8> {
    let mut h = vec![0u8; 512];
    h[..8].copy_from_slice(&MAGIC);
    h[0x18..0x1A].copy_from_slice(&0x3Eu16.to_le_bytes());
    h[0x1A..0x1C].copy_from_slice(&3u16.to_le_bytes());
    h[0x1C..0x1E].copy_from_slice(&0xFFFEu16.to_le_bytes());
    h[0x1E..0x20].copy_from_slice(&9u16.to_le_bytes());
    h[0x20..0x22].copy_from_slice(&6u16.to_le_bytes());
    put(&mut h, 0x2C, nf as u32);
    put(&mut h, 0x30, dir0 as u32);
    put(&mut h, 0x38, 0);
    put(&mut h, 0x3C, END);
    put(&mut h, 0x44, END);
    (0..109).for_each(|i| put(&mut h, 0x4C + 4 * i, if i < nf { i as u32 } else { FREE }));
    h
}

/// The directory entries (the root, then storages and streams in order of appearance) and the bytes of each stream.
fn entries<'a>(streams: &'a [(&str, Vec<u8>)]) -> (Vec<Entry>, Vec<&'a Vec<u8>>) {
    let mut v = vec![Entry {
        name: "Root Entry".into(),
        kind: 5,
        parent: 0,
        start: END,
        dim: 0,
        child: FREE,
        right: FREE,
    }];
    let mut data: Vec<&Vec<u8>> = Vec::new();
    for (p, b) in streams {
        let mut padre = 0;
        let parts: Vec<&str> = p.split('/').collect();
        for (i, n) in parts.iter().enumerate() {
            let last_one = i + 1 == parts.len();
            let t = if last_one { 2 } else { 1 };
            let es =
                (1..v.len()).find(|&j| v[j].parent == padre && v[j].name == *n && v[j].kind == t);
            padre = match es {
                Some(j) => j,
                None => {
                    v.push(Entry {
                        name: (*n).into(),
                        kind: t,
                        parent: padre,
                        start: END,
                        dim: 0,
                        child: FREE,
                        right: FREE,
                    });
                    if last_one {
                        data.push(b);
                    }
                    v.len() - 1
                }
            };
        }
    }
    (v, data)
}

/// Links the entries: the first child of a parent is its `child`, each next one the `right` of the one before.
fn siblings(v: &mut [Entry]) {
    let mut last_one: std::collections::HashMap<usize, usize> = Default::default();
    for j in 1..v.len() {
        let p = v[j].parent;
        match last_one.insert(p, j) {
            None => v[p].child = j as u32,
            Some(before) => v[before].right = j as u32,
        }
    }
}

/// The container holding `flussi` (path, bytes).
pub fn ole(streams: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut v, data) = entries(streams);
    siblings(&mut v);
    let nd = v.len().div_ceil(4);
    let setts = |n: usize| n.div_ceil(512);
    let ndata: usize = data.iter().map(|b| setts(b.len())).sum();
    let mut nf = 1;
    while nf * 128 < nf + nd + ndata {
        nf += 1;
    }
    assert!(nf <= 109, "container too large for the test writer");
    // the streams start after the FAT and the directory
    let mut fat = vec![FREE; nf * 128];
    (0..nf).for_each(|i| fat[i] = FATSECT);
    let dir0 = nf;
    (0..nd).for_each(|i| {
        fat[dir0 + i] = if i + 1 < nd {
            (dir0 + i + 1) as u32
        } else {
            END
        }
    });
    let mut at = nf + nd;
    let mut body: Vec<u8> = Vec::new();
    for (k, e) in v.iter_mut().skip(1).filter(|e| e.kind == 2).enumerate() {
        let b = data[k];
        e.dim = b.len() as u32;
        let n = setts(b.len());
        if n > 0 {
            e.start = at as u32;
            (0..n).for_each(|i| fat[at + i] = if i + 1 < n { (at + i + 1) as u32 } else { END });
            body.extend(b.iter());
            body.resize(body.len().div_ceil(512) * 512, 0);
            at += n;
        }
    }
    let h = scan_header(nf, dir0);
    let mut out = h;
    out.extend(fat.iter().flat_map(|x| x.to_le_bytes()));
    let mut d: Vec<u8> = v.iter().flat_map(entry).collect();
    d.resize(nd * 512, 0);
    out.extend(d);
    out.extend(body);
    out
}

/// `ole` as a program writes it while the run goes on: each long stream in blocks between the blocks of the others, each FAT sector just before the sectors it
/// lists. With `late_directory` the last sector of the directory is the last of the file.
pub fn ole_growing(streams: &[(&str, Vec<u8>)], late_directory: bool) -> Vec<u8> {
    let (mut v, data) = entries(streams);
    siblings(&mut v);
    let blocks = |b: &[u8]| b.len().div_ceil(512);
    // (place along the run, stream, block); a stream of one block is written at the start
    let mut plan: Vec<(u64, usize, usize)> = data
        .iter()
        .enumerate()
        .flat_map(|(k, b)| {
            let n = blocks(b);
            (0..n).map(move |j| {
                (
                    if n == 1 {
                        0
                    } else {
                        (j as u64 + 1) * 1000 / n as u64
                    },
                    k,
                    j,
                )
            })
        })
        .collect();
    plan.sort_unstable();
    let nd = v.len().div_ceil(4);
    let (dir, body) = (data.len(), plan.into_iter().map(|p| (p.1, p.2)));
    let late = usize::from(late_directory && nd > 1);
    let mut order: Vec<(usize, usize)> = (0..nd - late).map(|j| (dir, j)).collect();
    order.extend(body);
    order.extend((nd - late..nd).map(|j| (dir, j)));
    // the sectors, with a FAT sector at every 128th place
    let mut place: std::collections::HashMap<(usize, usize), u32> = Default::default();
    let mut at = 0u32;
    for o in &order {
        at += u32::from(at.is_multiple_of(128));
        place.insert(*o, at);
        at += 1;
    }
    let nf = (at as usize).div_ceil(128);
    assert!(nf <= 109, "container too large for the test writer");
    let mut fat = vec![FREE; nf * 128];
    (0..nf).for_each(|i| fat[128 * i] = FATSECT);
    for (&(k, j), &s) in &place {
        fat[s as usize] = place.get(&(k, j + 1)).copied().unwrap_or(END);
    }
    for (k, e) in v.iter_mut().filter(|e| e.kind == 2).enumerate() {
        e.dim = data[k].len() as u32;
        e.start = place.get(&(k, 0)).copied().unwrap_or(END);
    }
    let mut table: Vec<u8> = v.iter().flat_map(entry).collect();
    table.resize(nd * 512, 0);
    let mut out = scan_header(nf, place[&(dir, 0)] as usize);
    (0..nf).for_each(|i| put(&mut out, 0x4C + 4 * i, 128 * i as u32));
    out.resize(512 * (at as usize + 1), 0);
    let mut write = |s: usize, b: &[u8]| out[512 * (s + 1)..][..b.len()].copy_from_slice(b);
    for (i, f) in fat.chunks(128).enumerate() {
        write(
            128 * i,
            &f.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>(),
        );
    }
    for (&(k, j), &s) in &place {
        let b = if k == dir { &table } else { data[k] };
        write(s as usize, &b[512 * j..b.len().min(512 * (j + 1))]);
    }
    out
}
