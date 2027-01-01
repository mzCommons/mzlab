//! The help text of `trace xic`.

pub const HELP_XIC: &str = "mzlab-cli trace xic: the extracted ion chromatogram of one m/z or of a list, as JSON (trace/1, trace-set/1) or CSV, the answers of the page's api/xic.

usage: mzlab-cli trace xic FILE (--mz M[,M...] | --sweep LO:HI:STEP) [--ppm P | --da D | --tol P[ppm]|D[da]] [--smooth 3|5] [--rt A,B] [--n N | --whole] [--id CHANNEL | --ms-level N] [--polarity +|-]
                           [--mz-offset DA|auto:MZ[@RT]] [--rt-ref MZ@RT[:S]] [--background SPEC] [--sample ID] [--format json|csv] [--out PATH] [--dry-run]
                           [--ions [--scan-type ems|epi|q1|sim|other] [--set fill_ms|dwell_ms|scan_s|step_da|mass_lo|mass_hi=V...]]

  --mz LIST   the ions' m/z, one or several separated by commas; one gives trace/1, several give trace-set/1 (a trace/1 per ion, in the order given)
  --sweep S   LO:HI:STEP, the centers LO+i*STEP (at most 20000): the bytes of --mz with that list, in one call; --tol defaults to STEP/2 da
  --ppm P     half-window in ppm of each m/z; --da D half-window in Da; --tol P ppm or D da (a suffix ppm or da is required); at most one of the three. With --mz and none, the window comes from the file, as on the site: at high
              resolution 5 ppm on centroids and the width of the peaks on a profile, else 0.5 Da; stderr and evidence.tolerance_ppm say it (--dry-run: null)
  --smooth K  smooth every trace with the engine's filter before the window is cut: 3 (1-2-1) or 5 (1-4-6-4-1); the evidence names it
  --rt A,B    keep the points with A <= rt <= B (minutes)
  --n N       at most about 2N points per trace: the lowest and the highest of N equal intervals, after --rt (trace chrom's reduction); evidence.thinning
              logs the points kept and dropped, stderr too; the CSV of several ions keeps the rows any column keeps; default N = 2000 for JSON (a trace of up to 4000 points stays whole); the CSV stays whole
  --whole     every point, no cap; not with --n
  --id ID     only the scans of a channel `file channels` lists (ms:<key>, dd:<level>); without it a run that writes full and SIM scans in turn gives the full
              scans, or the SIM scans when only they have signal at M: evidence.scan_type says which (full, sim); not with --sweep, --ms-level, --polarity, --rt-ref, --ions
  --ms-level N the level of the scans summed (default 1)
  --polarity  the + or - part of a mixed-polarity file (a file with no such part gives an empty trace, counted in the evidence)
  --mz-offset the instrument's m/z offset (observed - true, |DA| <= 0.6): windows center on M + offset and the trace reports M; auto:MZ[@RT] measures it per file on that ion;
              +:SPEC,-:SPEC gives one per polarity (that of --polarity, else of the file's scans: a file with both needs --polarity, exit 2)
  --rt-ref    an internal RT reference: the tallest peak of ion MZ within RT +- S min (default 0.6) gives the shift of the file (apex - RT) and every RT is
              written in its frame (rt - shift, --rt cuts that frame); a weak, clipped (edge) or ambiguous (second peak >= half) reference moves nothing;
              evidence.rt_shift_min and evidence.rt_ref (apex, S/N, runner_up, status) and stderr say what it found; the route is api/xic?..&rtref=
  --background SPEC  the background of the Data view taken off each whole trace before --rt: auto[:w=MIN,zd=MIN] | poly[:order=N,below=PCT,tol=T] | arpls[:lam=L,ratio=R] | mean:A-B | median:A-B | line:A-B,C-D; evidence.background and stderr say what it found; not with --ions
  --sample ID the sample of a file with several (.wiff); default the first
  --format F  json (default) or csv: rt_min,intensity for one m/z, rt_min then one xic:<mz> column per ion for several (they share the scans)
  --out PATH  write there instead of the standard output
  --ions      opt-in second scale: each trace gets the member \"ions\" (CSV: column ions, or ions:<mz> after xic:<mz>), ions = cps x the seconds one point accumulates
              ions (dwell_ms sim, scan_s*step_da/(mass_hi-mass_lo) q1/ems/epi, never fill_ms; else 1 / the ion quantum of the data); evidence.ion_scale and ion_scale_choice say where
              it came from, stderr too; --scan-type names the scan type (else read from the scans), --set the method values (a transition dwell is read from method/1); no factor: cps only
  --dry-run   print the extraction that would run (xicplan/1: ions, window in Da, level, smoothing, sweep) and read nothing (auto: only the data of the estimate); a missing file is still exit 4

One call per file answers every ion of a list (--mz M1,M2,... or --sweep), never one call per ion; their peaks in every file in one call:
`peak table --traces A.json --traces B.json --auto` on the --out of each file. A target list of SIM ions / SRM transitions: the Flow step chrom.transitions.";
