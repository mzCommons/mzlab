# Trial for a QTRAP lab: 30 minutes, one peak

We are asking people from other labs to try mzLab on a task they already know, then tell us what worked and what did not. You need a computer or tablet with Chrome, Edge, Firefox or Safari, and one 3200 QTRAP MRM run from your own lab. If you have no file at hand, use "Try example files" on the start screen: it holds public MRM runs, and you can skip the comparison in step 5.

Your files never leave your computer ([privacy](privacy.md)). Do not send us your files or sample names.

## The task

1. Open <https://mzcommons.github.io/mzlab/>. If you prefer an app, the downloads are listed in [`DOWNLOAD.md`](../../DOWNLOAD.md). The first visit takes a minute; later visits are faster.
2. Drag your `.wiff` file onto the window together with its `.wiff.scan` file (same name). mzLab makes one mzML per sample.
3. Press "+ MRM transitions" in the row above the plots and look for one transition you know.
4. Integrate one peak (automatic integration, then fix the edges by hand if they are wrong). The table of areas appears below the plots: save it with "Download xlsx".
5. Integrate the same peak in the software you normally use. Write down both areas. The difference is (mzLab area − your area) ÷ your area × 100, in percent.

## What to send back

Fill in the [trial report](https://github.com/mzCommons/mzlab/issues/new?template=trial-report.yml). It asks for the instrument and software versions, the steps you finished, the two areas as a percent difference, and any problem. The version of mzLab is under the "i" button at the top.

You can stop at any step. A report that says "step 2 failed" is as useful as a full one. If the file did not open, tell us the instrument and the message, with any file or sample name in it replaced by `X`; there is also [a page for files mzLab cannot read](send-files.md).

## Privacy of the report

The form asks for an optional name and affiliation, and nothing else personal. Reports are public on GitHub. Tick the consent box only if you want us to name you in the thanks page and in the paper.
