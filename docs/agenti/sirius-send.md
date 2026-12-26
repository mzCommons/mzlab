# Spectra to an open SIRIUS (`sirius-send/1`)

- **What**: `crates/mzlab-cli/src/sirius_send.rs` (`cmd::sirius::delivery`) hands the compounds of a `.ms` text to the SIRIUS 6 that is open on the same computer. The `.ms` is the one mzLab already writes (`spectrum export --format sirius`, the feature-table export), so the delivery chooses and changes nothing. A compound with several MS2 keeps them all; a multiply charged ion or one with no MS2 peak is named in `skipped`.
- **Rule**: mzLab only delivers. It never starts a computation: the structure search of SIRIUS uses an outside server, so the user starts it inside SIRIUS. No account, password or token is read, asked for or stored; the user logs in inside SIRIUS.
- **How**: SIRIUS writes the port of its REST service in `.sirius/sirius-6.port` of the home folder. The calls go to `127.0.0.1` only, with no proxy and no redirect: `GET info`, `account/isLoggedIn`, `account/` (is the API in the active subscription), `projects`; then `POST projects/{id}/aligned-features` with one `FeatureImport` per compound (`externalFeatureId` = its name). The project is the one asked for, else the only one open, else `mzLab`, opened or made.
- **Errors**: `err.sirius.closed` (not open), `.login` (nobody logged in), `.api` (the subscription has no API), `.refused`, `.count` (a part only), `.empty`, `.ms`, `.project`, `.other`.
- **CLI**: `mzlab-cli sirius status`, `mzlab-cli sirius send FILE|- [--name NAME] [--dry-run] [--port N]`. The dry run gives counts, never peaks. MCP has both, from the catalogue.
- **App**: rpc op `sirius` (`ms` = the text). «Send to SIRIUS» is in the SIRIUS dialog of an MS2 spectrum (`fair.js`) and in the export step of the feature table (`38_feature_export.js`).
- **Site**: no delivery. SIRIUS answers 403 to every web origin that is not `localhost`, so the button is grey and the `.ms` download stays.
- **Way back**: the tables SIRIUS writes are read as `candidates/1` by the return route of the feature table (`table attrib`). Sending the same file twice adds the features twice.
- **Tests**: `sirius_send_tests.rs`, against a fake service on the loopback address.
