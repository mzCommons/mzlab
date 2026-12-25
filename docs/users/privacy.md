# Privacy

- mzLab reads your laboratory files locally. The web app has no visitor analytics, tracking cookies or sign-in. GitHub Pages [logs visitor IP addresses for security](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages#data-collection). The project does not receive those logs.
- **Reports are public.** Leave out names, patient or sample identifiers, sensitive results and confidential details. A public issue may be indexed, emailed and copied. Removing it later cannot recall those copies.
- "Report bug" and "Suggest" (the "i" button, Help & contact) start with your description. Choose any optional diagnostic fields yourself. Review the title and body, including any shortening. Cancel to keep editing. Confirming sends that text and report type to `mzlab-feedback.fedecrista.workers.dev` (Cloudflare), which uses your IP address for rate limiting and creates a public GitHub issue. No GitHub account is needed. The separate error dialog includes diagnostic information by default. Check its text before pressing Send.
- A file of a version mzLab has never met: one question per version asks what you want to share. "Info" sends the text you can read there (format version, instrument model, number of scans, size; no file or sample names) to the same host, as a public issue. "Header" adds how the file is built: the first bytes with every piece of text blanked (numbers such as the acquisition date stay), or the names of the tables, without the spectra. "Whole file" opens the public form, where you attach the file yourself. Closing the question sends nothing.
- Copy writes to your clipboard. GitHub opens an empty issue template on GitHub, which receives the page request. You decide what to paste and submit. Other links, such as a chemical search or the file donation form, can include a query or diagnostic details in the address. Opening them shares those details with the destination even if you never submit a form.
- What stays in the browser: session, drawings, progress and, for large files, a copy of the files and their indexes in the site's storage space (IndexedDB, browser file storage and page cache). It stays on this computer and this browser only. To remove it: the **"New session"** button in the header (choose **"Delete everything"** to remove everything), or the site data in your browser settings. [What mzLab keeps in your browser](stored-data.md) lists every item with its reason and duration. On a shared computer, clear it at the end of the lesson.
- Desktop app: files are read from disk. Update checks contact the official site and GitHub releases. A copy installed from the Microsoft Store makes no such check, because the Store brings the new versions. Spectral libraries are downloaded from the official site when you ask for them. When you open the "Libraries" window, the app looks for newer files of the installed libraries, at most once a week. With no library installed it does not. User-initiated reports use the same feedback host.
- What the desktop app keeps: settings, sessions, indexes and recent results, in its own data folder on your computer. [DOWNLOAD.md](../../DOWNLOAD.md) says where the folder is and how to remove it.
- See [GitHub privacy](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement) and [Cloudflare privacy](https://www.cloudflare.com/privacypolicy/) for provider practices.
- Reports: in public issues, do not attach laboratory data or personal data.
- Donating a file: the "Donate this file" link, shown when a file cannot be read fully, opens a public form on GitHub. The format, size, version and error message travel in the link so the form is filled in; the file name and paths do not. Nothing is published until you submit the form yourself, and mzLab never uploads the file. See [send-files.md](send-files.md).
- Questions about privacy: open a private report at <https://github.com/mzCommons/mzlab/security/advisories/new> (as in [SECURITY.md](../../.github/SECURITY.md)).

## Assistant of the desktop app (off until you turn it on)
- The desktop app has an optional assistant for the Flow page. It uses generative AI. It is off by default, and nothing is sent until you turn it on in Settings and give your consent.
- Where requests go: directly to the provider you choose (Anthropic, OpenAI or Google) with your own key, or to a model that runs on your computer (Ollama), and then nothing leaves it. mzLab has no server in between and receives nothing.
- What is sent: your messages, the Flow plan, and summaries that mzLab computes from your open files. "What will be sent" shows the exact text first. "Hide file names" replaces the names with f1, f2 and so on. Raw files and whole spectra are never sent.
- The provider keeps and uses what it receives under its own terms and your contract with it.
- Your key stays in a file of the app on your computer. "Forget key" deletes it. "Revoke consent and turn off" stops the assistant.
- Answers can be wrong. To report a wrong or unsuitable answer, use "Report bug" (the "i" button, Help & contact).

<!-- assistant-on: when the public assistant is switched on (proxy PHASE above "0" and its host added to the security policy), replace this comment with the section below, unchanged. tests/test_privacy_csp.py fails until then.
## The assistant (only if you turn it on)
- The assistant is off by default. Nothing is sent until you turn it on and give consent; without consent everything else works.
- What it sends: your messages, and a summary mzLab computes from your open files (instrument, acquisition, peak and parameter numbers; file names replaced by f1, f2…). Raw files never leave your computer.
- To whom: mzLab's relay on Cloudflare, which passes the request to Anthropic's Claude. Anthropic processes it under its commercial API terms and does not train on it.
- What is kept: nothing by mzLab. The relay writes no log; for its spending limits it keeps a counter on a scrambled IP (a hash with a salt that changes every day), deleted every 24 hours.
- To avoid it: do not turn the assistant on, or press "Revoke consent and turn off" in its settings.
-->
