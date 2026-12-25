//! The zlib stream that zlib 1.2 and 1.3 write at level 6 for a whole buffer, bit for bit (`deflate_slow` and `trees.c`: window 32 kB, memory level 8).
//! The arrays of the example files are such streams; the page of the app keeps the numbers (`web_file.rs`), half the size, and gets the file back with this.
//! The crates in the tree write other bytes for the same data (zlib-ng matching). `web_file.py` keeps apart only what zlib itself gives back.

const WINDOW: usize = 1 << 15;
const MIN_LOOKAHEAD: usize = 258 + 3 + 1;
const MAX_DIST: usize = WINDOW - MIN_LOOKAHEAD;
/// Symbols of a block: `sym_end` of zlib with memory level 8.
const BLOCK: usize = (1 << 14) - 1;
const END: usize = 256;

const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const BL_EXTRA: [u8; 19] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
const BL_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The code of a match length - 3. The extra bits are the low bits of the value, here and in `dist_code`.
fn len_code(l: usize) -> usize {
    match l {
        255 => 28,
        0..=7 => l,
        _ => {
            let b = l.ilog2() as usize;
            4 * (b - 1) + (l >> (b - 2) & 3)
        }
    }
}

/// The code of a distance - 1.
fn dist_code(d: usize) -> usize {
    if d < 2 {
        return d;
    }
    let b = d.ilog2() as usize;
    2 * b + (d >> (b - 1) & 1)
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, v: usize, n: u8) {
        self.acc |= (v as u64) << self.n;
        self.n += u32::from(n);
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// The lowest `n` bits of `v`.
    fn low(&mut self, v: usize, n: u8) {
        self.put(v & ((1 << n) - 1), n);
    }

    fn align(&mut self) {
        if self.n > 0 {
            self.put(0, (8 - self.n) as u8);
        }
    }
}

/// A Huffman tree as zlib builds it: lengths and reversed codes, the last used symbol, and what the block costs with it and with the fixed codes.
struct Tree {
    len: Vec<u8>,
    code: Vec<u16>,
    last: usize,
    cost: i64,
    fixed_cost: i64,
}

fn codes(len: &[u8]) -> Vec<u16> {
    let mut count = [0u16; 16];
    for &l in len.iter().filter(|l| **l > 0) {
        count[l as usize] += 1;
    }
    let mut next = [0u16; 16];
    for b in 1..16 {
        next[b] = (next[b - 1] + count[b - 1]) << 1;
    }
    len.iter()
        .map(|&l| {
            if l == 0 {
                return 0;
            }
            let c = next[l as usize];
            next[l as usize] += 1;
            c.reverse_bits() >> (16 - l)
        })
        .collect()
}

/// The nodes still to join, the rarest first (`at[1]`).
struct Heap {
    at: Vec<usize>,
    freq: Vec<u32>,
    depth: Vec<u8>,
}

impl Heap {
    fn smaller(&self, a: usize, b: usize) -> bool {
        (self.freq[a], self.depth[a]) <= (self.freq[b], self.depth[b])
    }

    fn down(&mut self, mut k: usize) {
        let v = self.at[k];
        let mut j = k * 2;
        while j < self.at.len() {
            if j + 1 < self.at.len() && self.smaller(self.at[j + 1], self.at[j]) {
                j += 1;
            }
            if self.smaller(v, self.at[j]) {
                break;
            }
            self.at[k] = self.at[j];
            k = j;
            j *= 2;
        }
        self.at[k] = v;
    }

    /// The two rarest become one node until one is left: the nodes from the root down, and the parent of each.
    fn join(&mut self, n: usize) -> (Vec<usize>, Vec<usize>) {
        let (mut order, mut up) = (Vec::with_capacity(2 * n), vec![0usize; 2 * n + 1]);
        while self.at.len() > 2 {
            let a = self.at.swap_remove(1);
            self.down(1);
            let (b, node) = (self.at[1], self.freq.len());
            order.extend([a, b]);
            self.freq.push(self.freq[a] + self.freq[b]);
            self.depth.push(self.depth[a].max(self.depth[b]) + 1);
            up[a] = node;
            up[b] = node;
            self.at[1] = node;
            self.down(1);
        }
        order.push(self.at[1]);
        order.reverse();
        (order, up)
    }
}

/// Moves the codes over the limit back under it.
fn shorten(count: &mut [i32; 16], mut over: i32, max: usize) {
    while over > 0 {
        let b = (1..max).rev().find(|b| count[*b] > 0).unwrap_or(1);
        count[b] -= 1;
        count[b + 1] += 2;
        count[max] -= 1;
        over -= 2;
    }
}

/// `build_tree` of zlib: `extra` = extra bits of the symbols from `base`, `fixed` = lengths of the fixed code (none for the tree of the lengths).
fn tree(
    counts: &[u32],
    extra: &[u8],
    base: usize,
    max: usize,
    fixed: Option<&dyn Fn(usize) -> i64>,
) -> Tree {
    let n = counts.len();
    let mut h = Heap {
        at: vec![0],
        freq: counts.to_vec(),
        depth: vec![0; n],
    };
    let (mut cost, mut fixed_cost) = (0i64, 0i64);
    h.at.extend((0..n).filter(|s| counts[*s] > 0));
    let mut last = h.at.last().copied().filter(|_| h.at.len() > 1);
    while h.at.len() < 3 {
        // at least two codes, as pkzip wants
        let s = if last.is_none_or(|l| l < 2) {
            last.map_or(0, |l| l + 1)
        } else {
            0
        };
        last = last.max(Some(s));
        h.at.push(s);
        h.freq[s] = 1;
        cost -= 1;
        fixed_cost -= fixed.map_or(0, |f| f(s));
    }
    let last = last.unwrap_or(0);
    for k in (1..=(h.at.len() - 1) / 2).rev() {
        h.down(k);
    }
    let (order, up) = h.join(n);
    let freq = h.freq;
    // gen_bitlen: from the root down, then the lengths over the limit are brought back
    let mut len = vec![0u8; 2 * n + 1];
    let mut count = [0i32; 16];
    let mut over = 0;
    for &s in &order[1..] {
        let mut b = len[up[s]] as usize + 1;
        if b > max {
            b = max;
            over += 1;
        }
        len[s] = b as u8;
        if s > last {
            continue;
        }
        count[b] += 1;
        let x = if s >= base {
            i64::from(extra[s - base])
        } else {
            0
        };
        cost += i64::from(freq[s]) * (b as i64 + x);
        fixed_cost += i64::from(freq[s]) * fixed.map_or(0, |f| f(s) + x);
    }
    if over > 0 {
        shorten(&mut count, over, max);
        let mut leaves = order.iter().rev().filter(|s| **s <= last);
        for b in (1..=max).rev() {
            for &s in leaves.by_ref().take(count[b] as usize) {
                cost += (b as i64 - i64::from(len[s])) * i64::from(freq[s]);
                len[s] = b as u8;
            }
        }
    }
    len.truncate(n);
    Tree {
        code: codes(&len),
        len,
        last,
        cost,
        fixed_cost,
    }
}

/// The lengths of a tree as the code of the lengths writes them: (symbol, value of the extra bits).
fn runs(len: &[u8]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (mut i, mut before) = (0, None);
    while i < len.len() {
        let l = len[i];
        // zlib counts at most 138 zeros, 7 equal lengths, 6 when they go on from the run before
        let (most, least) = if l == 0 {
            (138, 3)
        } else if before == Some(l) {
            (6, 3)
        } else {
            (7, 4)
        };
        let n = len[i..].iter().take(most).take_while(|x| **x == l).count();
        if n < least {
            out.extend(std::iter::repeat_n((l as usize, 0), n));
        } else if l != 0 {
            let first = usize::from(before != Some(l));
            out.extend(std::iter::repeat_n((l as usize, 0), first));
            out.push((16, n - first - 3));
        } else if n <= 10 {
            out.push((17, n - 3));
        } else {
            out.push((18, n - 11));
        }
        before = Some(l);
        i += n;
    }
    out
}

fn fixed_len(s: usize) -> i64 {
    match s {
        0..=143 => 8,
        144..=255 => 9,
        256..=279 => 7,
        _ => 8,
    }
}

/// One block: `syms` = (0, byte) or (distance, length - 3); `raw` = its bytes.
fn block(w: &mut Bits, syms: &[(u16, u8)], raw: &[u8], last: bool) {
    let (mut lf, mut df) = ([0u32; 286], [0u32; 30]);
    lf[END] = 1;
    for &(d, l) in syms {
        if d == 0 {
            lf[l as usize] += 1;
        } else {
            lf[END + 1 + len_code(l as usize)] += 1;
            df[dist_code(d as usize - 1)] += 1;
        }
    }
    let lt = tree(&lf, &LEN_EXTRA, END + 1, 15, Some(&fixed_len));
    let dt = tree(&df, &DIST_EXTRA, 0, 15, Some(&|_| 5));
    let runs = [runs(&lt.len[..=lt.last]), runs(&dt.len[..=dt.last])].concat();
    let mut bf = [0u32; 19];
    runs.iter().for_each(|r| bf[r.0] += 1);
    let bt = tree(&bf, &BL_EXTRA, 0, 7, None);
    let sent = BL_ORDER
        .iter()
        .rposition(|s| bt.len[*s] != 0)
        .unwrap_or(0)
        .max(3)
        + 1;
    let cost = (lt.cost + dt.cost + bt.cost + 3 * sent as i64 + 14 + 3 + 7) >> 3;
    let fixed = (lt.fixed_cost + dt.fixed_cost + 3 + 7) >> 3;
    let best = cost.min(fixed);
    if raw.len() as i64 + 4 <= best {
        w.put(usize::from(last), 3);
        w.align();
        w.put(raw.len(), 16);
        w.put(raw.len() ^ 0xffff, 16);
        w.out.extend(raw);
        return;
    }
    let (ll, lc, dl, dc);
    if fixed == best {
        w.put(2 + usize::from(last), 3);
        ll = (0..288).map(|s| fixed_len(s) as u8).collect::<Vec<_>>();
        dl = vec![5u8; 30];
        lc = codes(&ll);
        dc = codes(&dl);
    } else {
        w.put(4 + usize::from(last), 3);
        w.put(lt.last - 256, 5);
        w.put(dt.last, 5);
        w.put(sent - 4, 4);
        BL_ORDER[..sent]
            .iter()
            .for_each(|s| w.put(bt.len[*s] as usize, 3));
        for (s, x) in runs {
            w.put(bt.code[s] as usize, bt.len[s]);
            w.put(x, BL_EXTRA[s]);
        }
        (ll, lc, dl, dc) = (lt.len, lt.code, dt.len, dt.code);
    }
    for &(d, l) in syms {
        if d == 0 {
            w.put(lc[l as usize] as usize, ll[l as usize]);
            continue;
        }
        let c = len_code(l as usize);
        w.put(lc[END + 1 + c] as usize, ll[END + 1 + c]);
        w.low(l as usize, LEN_EXTRA[c]);
        let c = dist_code(d as usize - 1);
        w.put(dc[c] as usize, dl[c]);
        w.low(d as usize - 1, DIST_EXTRA[c]);
    }
    w.put(lc[END] as usize, ll[END]);
    if last {
        w.align();
    }
}

/// Where the strings of three bytes were seen last. Positions are of the whole buffer; `floor` = start of the window of zlib, whose first byte is never matched.
struct Seen<'a> {
    data: &'a [u8],
    head: Vec<u32>,
    prev: Vec<u32>,
    floor: usize,
}

impl Seen<'_> {
    /// Notes the string at `i`; the place it was seen before (0: never).
    fn insert(&mut self, i: usize) -> usize {
        let d = &self.data[i..i + 3];
        let h = (usize::from(d[0]) << 10 ^ usize::from(d[1]) << 5 ^ usize::from(d[2])) & 0x7fff;
        let before = self.head[h];
        self.prev[i % WINDOW] = before;
        self.head[h] = i as u32;
        before as usize
    }

    /// The longest match of `i` longer than `best`, from the place `at` back: (length, start).
    fn longest(
        &self,
        i: usize,
        mut at: usize,
        mut best: usize,
        mut start: usize,
    ) -> (usize, usize) {
        let scan = &self.data[i..self.data.len().min(i + 258)];
        let nice = scan.len().min(128);
        let mut chain = if best >= 8 { 32 } else { 128 };
        let limit = self.floor.max(i.saturating_sub(MAX_DIST));
        loop {
            let m = &self.data[at..];
            if best < scan.len() && m[best] == scan[best] {
                let n = scan.iter().zip(m).take_while(|(a, b)| a == b).count();
                if n > best {
                    (best, start) = (n, at);
                    if n >= nice {
                        break;
                    }
                }
            }
            at = self.prev[at % WINDOW] as usize;
            chain -= 1;
            if at <= limit || chain == 0 {
                break;
            }
        }
        (best.min(scan.len()), start)
    }
}

fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for c in data.chunks(5552) {
        for &x in c {
            a += u32::from(x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

/// `zlib.compress(data)` of Python with the zlib library.
pub fn compress(data: &[u8]) -> Vec<u8> {
    let mut w = Bits::default();
    w.out.extend([0x78, 0x9c]);
    let mut seen = Seen {
        data,
        head: vec![0; WINDOW],
        prev: vec![0; WINDOW],
        floor: 0,
    };
    let mut syms: Vec<(u16, u8)> = Vec::with_capacity(BLOCK);
    let end = data.len();
    // `filled` = end of the part of the buffer that zlib has in its window of 64 kB; it slides by 32 kB when less than a match is left
    let (mut filled, mut from, mut i) = (end.min(2 * WINDOW), 0, 0);
    let (mut len, mut start, mut pending) = (2, 0, false);
    while i < end {
        if filled - i < MIN_LOOKAHEAD && i - seen.floor >= WINDOW + MAX_DIST {
            seen.floor += WINDOW;
            filled = end.min(seen.floor + 2 * WINDOW);
        }
        let before = if end - i >= 3 { seen.insert(i) } else { 0 };
        let (last_len, last_start) = (len, start);
        len = 2;
        if before > seen.floor && last_len < 16 && i - before <= MAX_DIST {
            (len, start) = seen.longest(i, before, last_len, start);
            if len == 3 && i - start > 4096 {
                len = 2;
            }
        }
        if last_len >= 3 && len <= last_len {
            syms.push(((i - 1 - last_start) as u16, (last_len - 3) as u8));
            for k in i + 1..i + last_len - 1 {
                if k + 3 <= end {
                    seen.insert(k);
                }
            }
            i += last_len - 1;
            (pending, len) = (false, 2);
            if syms.len() == BLOCK {
                block(&mut w, &syms, &data[from..i], false);
                syms.clear();
                from = i;
            }
        } else {
            if pending {
                syms.push((0, data[i - 1]));
                if syms.len() == BLOCK {
                    block(&mut w, &syms, &data[from..i], false);
                    syms.clear();
                    from = i;
                }
            }
            pending = true;
            i += 1;
        }
    }
    if pending {
        syms.push((0, data[end - 1]));
    }
    block(&mut w, &syms, &data[from..], true);
    w.align();
    w.out.extend(adler(data).to_be_bytes());
    w.out
}

#[cfg(test)]
#[path = "zlib_six_tests.rs"]
mod tests;
