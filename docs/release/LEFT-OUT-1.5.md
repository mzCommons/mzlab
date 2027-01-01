# Fixes of `main` left out of release/1.5

Read by `tools/release_left.py`. Each one is on `main` and goes out with 1.5.1.

- #10375: only the suggested name of a downloaded Flow file, its content is right; merged after the tested commit.
- #10395: only for a sample time of hundreds of digits typed by hand in Flow; merged after the tested commit.
- #10450: in the app, a cancelled quit leaves the next quit without the question about running jobs; no result changes, and version 1.4.3 does the same; merged after the final checks.
