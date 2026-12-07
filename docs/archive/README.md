# Archive

Reports kept for reference. They describe the code as it was when they were
written, so file paths, line numbers and dependency lists in them are out of
date. Check the current source before acting on anything here.

- `SECURITY_AUDIT_ISSUE_17.md`: threat model for the graphics layer (asset
  loading, shaders, GPU/windowing dependencies, resource caps). Issue #17
  chose the renderer; the threats still apply to the `graphics` feature.
- `DETERMINISM_TESTING_IMPACT_ISSUE_17.md`: why the renderer must stay a
  read-only, post-tick consumer of simulation state, and how that is tested.
