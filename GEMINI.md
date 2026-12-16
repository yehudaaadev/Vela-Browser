# Oxyn Workspace Agent Rules

## Parallel Stage Execution
- When executing a multi-stage plan and a completed stage enters a build, test, lint, or audit command (such as `npm run build`, `npm test`, `npm audit`, `cargo test`, `cargo clippy`, or release bundling), launch that command asynchronously in the background and immediately proceed with the next independent stage or file edits while waiting for it to complete.
- Never block idle waiting on a test/build run when independent implementation, test authoring, or documentation work for subsequent stages can be done in parallel.
