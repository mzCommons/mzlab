# Run it from the command line

Goal: the same steps as the interface, in a script, with the same results.

1. Download `mzlab-cli` from the [latest release](https://github.com/mzCommons/mzlab/releases/latest), or use `mzlab cli <command>` from the desktop app.
2. Describe the file.
   ```
   mzlab-cli file info run.mzML --json
   ```
3. Extract an ion.
   ```
   mzlab-cli trace xic run.mzML --mz 301.1410 --ppm 5 --format csv > xic.csv
   ```
4. Compute an isotope pattern.
   ```
   mzlab-cli ion pattern C15H10O5 "[M+H]+"
   ```
5. Build a feature table ([Feature tables](../cli/features.md)).
6. Check what a command can do. `mzlab-cli commands --json` lists every command; each has `--help`.

Scripts should read the exit code (see [mzlab-cli](../cli/index.md)) and take data from stdout; progress and errors go to stderr. For an AI assistant that drives these commands, see [AI assistants (MCP)](../cli/mcp.md).
