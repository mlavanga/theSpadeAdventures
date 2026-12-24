// The last thing that a script says.

/**
 * Prints a report as JSON and ends the program, with exit code 0 only if the report is `ok`. Whoever calls `process.exit` right after printing
 * loses everything that does not fit into the pipe at once: more than 64 KB on Linux.
 */
export function finish(report) {
  process.stdout.write(`${JSON.stringify(report, null, 2)}\n`, () => process.exit(report.ok ? 0 : 1))
}
