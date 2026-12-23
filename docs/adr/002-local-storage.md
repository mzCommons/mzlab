# 002 · Local storage and network boundaries

**Decision.** Read and analyze samples locally. Load optional reader code as needed. Keep external communication separate from routine analysis.

**Reason.** A user can inspect instrument data without submitting it to a service. Downloading every reader up front would increase the initial transfer.

**Implementation.** The [service worker](../../mzlab/web/sw.js) manages cached resources. The [module loader](../../mzlab/web/lettori-modulo.js) can put converted mzML in the browser's origin-private file system. A reader that has never been fetched may require connectivity. Clearing site data can remove stored files and cached modules. The browser store is not a backup. Every stored item, with its reason and duration, is listed in [stored-data.md](../users/stored-data.md).

**Exceptions.** The site host sees page requests. Confirming a report sends the reviewed text for publication. Where available, the optional assistant requires consent. The desktop updater and external links have separate network behavior. Consult the [privacy notice](../users/privacy.md) and [security policy](../../.github/SECURITY.md) before changing any destination.

**Checks.** The first command checks the privacy text against the security policy. The browser test exercises the MRM example workflow described in [the test](../../tests_e2e/e2e_zero_egress.py) with the assistant off. It checks destinations during that workflow, not the contents of all possible requests.

```sh
python3 -m pytest -q tests/test_privacy_csp.py
python3 tools/verifica.py --only e2e_zero_egress
```

**Replacement.** A [successor](README.md) must describe new destinations, payloads, consent, retention and deletion, and include matching tests.
