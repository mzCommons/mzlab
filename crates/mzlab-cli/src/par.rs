//! `par_map`: the independent per-file passes of `features` on a pool of threads and the index + detect stage of `features` built on it.

use crate::open;
use mzlab_core::error::Result;
use mzlab_ops::run::feat::run;
use std::path::PathBuf;

#[path = "features_note.rs"]
mod features_note;
#[path = "features_report.rs"]
pub(crate) mod features_report;

/// `f(0..n)` on up to one thread per core (the order of the results is the order of the indices); in sequence on WASI, which has no threads.
pub(crate) fn par_map<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    par_map_with(
        std::thread::available_parallelism().map_or(1, |w| w.get()),
        n,
        f,
    )
}

/// `par_map` on exactly `workers` threads (1 is the sequential pass): lets a test compare the bytes of one worker and of many.
#[cfg_attr(target_family = "wasm", allow(unused_variables))]
pub(crate) fn par_map_with<T: Send>(
    workers: usize,
    n: usize,
    f: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    #[cfg(not(target_family = "wasm"))]
    {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Mutex;
        if workers > 1 && n > 1 {
            let next = AtomicUsize::new(0);
            let slots = Mutex::new((0..n).map(|_| None).collect::<Vec<_>>());
            std::thread::scope(|s| {
                for _ in 0..workers.min(n) {
                    s.spawn(crate::idx_cache::carry(|| loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        if k >= n {
                            break;
                        }
                        let seen = crate::partial_read::count();
                        let r = (f(k), crate::partial_read::take(seen));
                        slots.lock().unwrap_or_else(|e| e.into_inner())[k] = Some(r);
                    }));
                }
            });
            let slots = slots.into_inner().unwrap_or_else(|e| e.into_inner());
            // a partial read is recorded on the thread that read: the caller says it, in file order
            let answers = slots.into_iter().flatten().map(|(r, lost)| {
                crate::partial_read::give(lost);
                r
            });
            return answers.collect();
        }
    }
    (0..n).map(f).collect()
}

/// The recipe, the `.mzfeatf` bytes and the weak candidates of each file.
/// The `.mzfeatf` bytes and the weak candidates of one file.
type Pair = (Vec<u8>, Vec<u8>);

pub(crate) type Detected = (mzlab_feat::recipe::Recipe, Vec<Vec<u8>>, Vec<Vec<u8>>);

/// Index and detection of each file are independent: the pool takes the indexes largest first and starts a detection as soon as its index and the
/// recipe (made from the first index) exist, so no thread waits for the slowest index of the series. Results are in file order. Returns the
/// recipe, the `.mzfeatf` bytes and the weak candidates of each file.
pub(crate) fn index_and_detect(
    files: &[PathBuf],
    labels: &[String],
    idxs: &[PathBuf],
    params: &str,
) -> Result<Detected> {
    let mut detected = detect_all(files, labels, idxs, params)?;
    set_own_floors(&mut detected.0, idxs, params)?;
    features_note::report(&detected.0, idxs, files, labels);
    Ok(detected)
}

/// The recipe of file `k` of a series whose levels are measured (unit resolution): the file's own, as the browser makes it (`recipe_for` on its index), so a
/// series gives the same bytes in the site, the app and the CLI. Another recipe is the one of the series.
fn own_recipe<'a>(
    params: &str,
    ix: &mut mzlab_core::idxread::Index<std::fs::File>,
    base: &'a mzlab_feat::recipe::Recipe,
) -> Result<std::borrow::Cow<'a, mzlab_feat::recipe::Recipe>> {
    if !base.detect.axis.is_da() || (base.floor_basis.is_none() && base.min_height_basis.is_none())
    {
        return Ok(std::borrow::Cow::Borrowed(base));
    }
    let mut own = run::recipe_for(params, ix)?;
    own.screen.evidence = base.screen.evidence.clone();
    own.weak_files = base.weak_files;
    own.fill_gaps = base.fill_gaps;
    Ok(std::borrow::Cow::Owned(own))
}

/// The gap-filling floor each file measured on its own, for the alignment (`Screen::file_floors`; the series keeps its bytes when they are all alike).
fn set_own_floors(
    recipe: &mut mzlab_feat::recipe::Recipe,
    idxs: &[PathBuf],
    params: &str,
) -> Result<()> {
    if idxs.len() < 2 || !recipe.detect.axis.is_da() || recipe.floor_basis.is_none() {
        return Ok(());
    }
    let own = idxs
        .iter()
        .map(|p| Ok(own_recipe(params, &mut open(p)?, recipe)?.into_owned()))
        .collect::<Result<Vec<_>>>()?;
    recipe.screen.set_file_levels(own);
    Ok(())
}

/// The recipe with the collector of what the unit-resolution steps do by themselves (`features-report/1`); it never changes a byte of a table.
fn with_evidence(mut r: mzlab_feat::recipe::Recipe) -> mzlab_feat::recipe::Recipe {
    r.screen.evidence = Some(mzlab_feat::lrscreen::Evidence::new());
    r
}

/// The indexes of the series and its recipe, with no detection (`features --dry-run`).
pub(crate) fn index_only(
    files: &[PathBuf],
    labels: &[String],
    idxs: &[PathBuf],
    params: &str,
) -> Result<mzlab_feat::recipe::Recipe> {
    par_map(files.len(), |k| index_one(files, labels, idxs, k))
        .into_iter()
        .collect::<Result<Vec<()>>>()?;
    run::recipe_for(params, &mut open(&idxs[0])?)
}

/// `detect_all` for indexes that exist: the recipe from `params` and the detection of each file, no indexing (the trials of `estimate --optimize` detect the same files again
/// and again). Each file detects with the recipe of the layers on its own index, as a `features.detect` job of `flow run` and of the page does, so a trial
/// gives the table of the plan the map panel runs. The results are in file order.
pub(crate) fn detect_indexed(
    files: &[PathBuf],
    labels: &[String],
    idxs: &[PathBuf],
    params: &str,
) -> Result<Detected> {
    let mut recipe = with_evidence(run::recipe_for(params, &mut open(&idxs[0])?)?);
    let detected = par_map(files.len(), |k| {
        let own = with_evidence(run::recipe_for(params, &mut open(&idxs[k])?)?);
        detect_one(files, labels, idxs, k, (params, &own))
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    set_own_floors(&mut recipe, idxs, params)?;
    let (peaks, weak) = detected.into_iter().unzip();
    Ok((recipe, peaks, weak))
}

fn detect_all(
    files: &[PathBuf],
    labels: &[String],
    idxs: &[PathBuf],
    params: &str,
) -> Result<Detected> {
    let workers = std::thread::available_parallelism().map_or(1, |w| w.get());
    mzlab_core::centroids::after_large_build(crate::entry::heap::give_back);
    detect_all_with(files, labels, idxs, params, workers)
}

pub(crate) fn detect_all_with(
    files: &[PathBuf],
    labels: &[String],
    idxs: &[PathBuf],
    params: &str,
    workers: usize,
) -> Result<Detected> {
    #[cfg(not(target_family = "wasm"))]
    if workers >= 2
        && let Some(r) = pooled(files, labels, idxs, params, workers)
    {
        return r;
    }
    par_map_with(workers, files.len(), |k| index_one(files, labels, idxs, k))
        .into_iter()
        .collect::<Result<Vec<()>>>()?;
    let recipe = with_evidence(run::recipe_for(params, &mut open(&idxs[0])?)?);
    let detected = par_map_with(workers, files.len(), |k| {
        detect_one(files, labels, idxs, k, (params, &recipe))
    })
    .into_iter()
    .collect::<Result<Vec<_>>>()?;
    let (peaks, weak) = detected.into_iter().unzip();
    mzlab_feat::prof::report("features");
    Ok((recipe, peaks, weak))
}

/// File `k` as the progress lines name it: `PATH`, or `PATH@ID` for a sample chosen with `--sample`.
fn shown(files: &[PathBuf], labels: &[String], k: usize) -> String {
    let id = crate::flow_set::split_sample(&labels[k]).1;
    id.map_or(files[k].display().to_string(), |i| {
        format!("{}@{i}", files[k].display())
    })
}

fn index_one(files: &[PathBuf], labels: &[String], idxs: &[PathBuf], k: usize) -> Result<()> {
    eprintln!("index {}", shown(files, labels, k));
    // a later file of the same name has the column name as its label (`features`): a warning about it says that name
    let column = Some(labels[k].as_str())
        .filter(|l| !l.is_empty() && crate::flow_set::split_sample(l).1.is_none());
    mzlab_feat::prof::time("index", || {
        crate::partial_read::as_column(column, || {
            crate::build_index_of(
                &files[k],
                &labels[k],
                &idxs[k],
                mzlab_core::budget_auto::native_index_budget(),
            )
        })
    })
    // the files of a series are read side by side: the last progress line is not the one that failed
    .map_err(|e| crate::error_text::of_file(e, shown(files, labels, k)))
}

/// The strong peaks and the weak candidates of file `k`. A file that is centroided is centroided once for both; any other reads its index twice,
/// on a spare core when there is one.
fn detect_one(
    files: &[PathBuf],
    labels: &[String],
    idxs: &[PathBuf],
    k: usize,
    (params, recipe): (&str, &mzlab_feat::recipe::Recipe),
) -> Result<Pair> {
    eprintln!("detect {}", shown(files, labels, k));
    let name = column_of(files, labels, k);
    let mut ix = open(&idxs[k])?;
    let own = own_recipe(params, &mut ix, recipe)?;
    let cap = mzlab_core::budget::MemBudget::mb(mzlab_core::budget_auto::native_auto_mb()).cap();
    mzlab_ops::run::feat::estimate::detect_fits(&mut ix, &own, cap)?;
    if own.weak_files == 0 {
        return Ok((run::detect(&mut ix, &name, &own)?, Vec::new()));
    }
    if mzlab_feat::lrscreen::centroid_wanted(&mut ix, &own) {
        return run::detect_both(&mut ix, &name, &own);
    }
    let (strong, weak) = mzlab_core::spare::join2(
        || run::detect(&mut ix, &name, &own),
        || detect_weak_one(idxs, k, (params, recipe)),
    );
    Ok((strong?, weak?))
}

/// The name of file `k` in the table: a sample chosen with `--sample` is named by its label (`COLUMN@ID`), any other file by its own name.
fn column_of(files: &[PathBuf], labels: &[String], k: usize) -> String {
    let name = files[k]
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    match crate::flow_set::split_sample(&labels[k]) {
        (column, Some(_)) => column.to_string(),
        _ if labels[k].is_empty() => name,
        _ => labels[k].clone(),
    }
}

/// The weak candidates of file `k`, made beside the file so the alignment does not detect it again (the Flow does the same).
fn detect_weak_one(
    idxs: &[PathBuf],
    k: usize,
    (params, recipe): (&str, &mzlab_feat::recipe::Recipe),
) -> Result<Vec<u8>> {
    let mut ix = open(&idxs[k])?;
    let recipe = own_recipe(params, &mut ix, recipe)?;
    run::detect_weak(&mut ix, &recipe)
}

#[cfg(not(target_family = "wasm"))]
enum Job {
    Index(usize),
    Detect(usize),
}

/// What the threads of `pooled` share: the next job, the finished indexes, the recipe and the detections.
#[cfg(not(target_family = "wasm"))]
struct Pool {
    next: usize,
    indexed: Vec<Option<Result<()>>>,
    /// 0 = not yet, 1 = made, 2 = the first index or the recipe failed (the error is in `indexed[0]` or `recipe_err`).
    recipe_state: u8,
    recipe: Option<std::sync::Arc<mzlab_feat::recipe::Recipe>>,
    recipe_err: Option<mzlab_core::error::Error>,
    detected: Vec<Option<Result<Vec<u8>>>>,
    weak: Vec<Option<Result<Vec<u8>>>>,
    /// The partial reads of each index build, said by the caller in file order.
    lost: Vec<Vec<crate::partial_read::Partial>>,
}

/// Stores the recipe made from the first index (or why there is none) and lets the detections start.
#[cfg(not(target_family = "wasm"))]
fn set_recipe(st: &mut Pool, made: Option<Result<mzlab_feat::recipe::Recipe>>) {
    match made {
        Some(Ok(r)) => {
            st.recipe = Some(std::sync::Arc::new(r));
            st.recipe_state = 1;
        }
        Some(Err(e)) => {
            st.recipe_err = Some(e);
            st.recipe_state = 2;
        }
        None => st.recipe_state = 2,
    }
}

/// Stores the two detections of file `k`, or why there are none.
#[cfg(not(target_family = "wasm"))]
fn set_detected(st: &mut Pool, k: usize, made: Result<Pair>) {
    match made {
        Ok((peaks, weak)) => {
            st.detected[k] = Some(Ok(peaks));
            st.weak[k] = Some(Ok(weak));
        }
        Err(e) => st.detected[k] = Some(Err(e)),
    }
}

/// The first file first (the recipe waits for it), the others and then the detections largest first.
#[cfg(not(target_family = "wasm"))]
fn plan_jobs(files: &[PathBuf]) -> Vec<Job> {
    let size = |k: usize| std::fs::metadata(&files[k]).map_or(0, |m| m.len());
    let mut rest: Vec<usize> = (1..files.len()).collect();
    rest.sort_by_key(|&k| std::cmp::Reverse(size(k)));
    let mut jobs = vec![Job::Index(0)];
    jobs.extend(rest.iter().map(|&k| Job::Index(k)));
    let mut all: Vec<usize> = (0..files.len()).collect();
    all.sort_by_key(|&k| std::cmp::Reverse(size(k)));
    jobs.extend(all.iter().map(|&k| Job::Detect(k)));
    jobs
}

/// The result of a finished pool: the first error in file order, else the recipe and the detections.
#[cfg(not(target_family = "wasm"))]
fn collect(mut st: Pool) -> Result<Detected> {
    crate::partial_read::give(std::mem::take(&mut st.lost).concat());
    for r in st.indexed.iter_mut() {
        if let Some(Err(e)) = r.take() {
            return Err(e);
        }
    }
    if let Some(e) = st.recipe_err.take() {
        return Err(e);
    }
    let Some(recipe) = st.recipe.take() else {
        return Err(mzlab_core::error::Error::work_stopped("detect"));
    };
    let (mut peaks, mut weak) = (Vec::new(), Vec::new());
    for (p, w) in st.detected.iter_mut().zip(st.weak.iter_mut()) {
        for (r, into) in [(p, &mut peaks), (w, &mut weak)] {
            into.push(
                r.take()
                    .unwrap_or_else(|| Err(mzlab_core::error::Error::work_stopped("detect")))?,
            );
        }
    }
    let recipe = std::sync::Arc::try_unwrap(recipe).unwrap_or_else(|a| (*a).clone());
    Ok((recipe, peaks, weak))
}

/// `index_and_detect` on a pool of threads; `None` when there is only one thread (then the plain passes run).
#[cfg(not(target_family = "wasm"))]
fn pooled(
    files: &[PathBuf],
    labels: &[String],
    idxs: &[PathBuf],
    params: &str,
    workers: usize,
) -> Option<Result<Detected>> {
    use std::sync::{Condvar, Mutex};
    let n = files.len();
    if workers < 2 {
        return None;
    }
    let jobs = plan_jobs(files);
    let pool = Mutex::new(Pool {
        next: 0,
        indexed: (0..n).map(|_| None).collect(),
        recipe_state: 0,
        recipe: None,
        recipe_err: None,
        detected: (0..n).map(|_| None).collect(),
        weak: (0..n).map(|_| None).collect(),
        lost: (0..n).map(|_| Vec::new()).collect(),
    });
    let ready = Condvar::new();
    let lock = || pool.lock().unwrap_or_else(|e| e.into_inner());
    std::thread::scope(|s| {
        for _ in 0..workers.min(jobs.len()) {
            s.spawn(crate::idx_cache::carry(|| loop {
                let j = {
                    let mut st = lock();
                    let j = st.next;
                    st.next += 1;
                    j
                };
                let Some(job) = jobs.get(j) else { break };
                match *job {
                    Job::Index(k) => {
                        // a core in use: the passes that split in two use the others
                        let _core = mzlab_core::spare::busy(1);
                        let seen = crate::partial_read::count();
                        let r = index_one(files, labels, idxs, k);
                        let ok = r.is_ok();
                        lock().lost[k] = crate::partial_read::take(seen);
                        lock().indexed[k] = Some(r);
                        if k == 0 {
                            let made = ok.then(|| {
                                open(&idxs[0])
                                    .and_then(|mut ix| run::recipe_for(params, &mut ix))
                                    .map(with_evidence)
                            });
                            set_recipe(&mut lock(), made);
                        }
                        ready.notify_all();
                    }
                    Job::Detect(k) => {
                        let mut st = lock();
                        while st.recipe_state == 0 || st.indexed[k].is_none() {
                            st = ready.wait(st).unwrap_or_else(|e| e.into_inner());
                        }
                        let recipe = st.recipe.clone();
                        let indexed = matches!(st.indexed[k], Some(Ok(())));
                        drop(st);
                        if let (Some(recipe), true) = (recipe, indexed) {
                            let _core = mzlab_core::spare::busy(1);
                            let r = detect_one(files, labels, idxs, k, (params, &recipe));
                            set_detected(&mut lock(), k, r);
                        }
                    }
                }
            }));
        }
    });
    let out = collect(pool.into_inner().unwrap_or_else(|e| e.into_inner()));
    mzlab_feat::prof::report("features");
    Some(out)
}

/// The detections of a series in memory, with their weak candidates, as the source of the alignment.
pub(crate) struct Series(pub(crate) Vec<Vec<u8>>, pub(crate) Vec<Vec<u8>>);

impl mzlab_feat::slabs::Stored for Series {
    fn count(&self) -> usize {
        self.0.len()
    }
    fn bytes(&mut self, k: usize) -> Result<Vec<u8>> {
        Ok(self.0[k].clone())
    }
    fn weak(&mut self, k: usize) -> Result<Option<Vec<u8>>> {
        Ok(Some(self.1[k].clone()).filter(|w| !w.is_empty()))
    }
    fn part(
        &mut self,
        k: usize,
    ) -> Result<Option<(Box<dyn mzlab_core::idxread::ReadAt + '_>, u64)>> {
        let b = &self.0[k];
        Ok(Some((
            Box::new(mzlab_feat::store::Slice(b)),
            b.len() as u64,
        )))
    }
}

#[cfg(test)]
#[path = "par_threads_tests.rs"]
mod threads_tests;
