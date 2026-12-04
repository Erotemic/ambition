# One compilation per set of sources

This is `bevy_yarnspinner` 0.9.0 from crates.io, under its original licenses
(`MIT OR Apache-2.0`; the crates.io package ships no license files, so
`LICENSE-APACHE` here is the standard text). Its upstream source revision is
`f4b2f184ddaa2cac0d326ba0713ba0f4ffc28eef` (`crates/bevy_plugin`). The package's
tests and dev-dependencies are removed.

The patch is in `src/project/compilation.rs`, `compile_yarn_files`:

- it sorts the sources by file name and text before compiling, so a compilation
  no longer depends on the order a `HashSet` of handles yields;
- `compiled` keeps the last four compilations of this process, keyed by their
  sources, and returns a copy when the same sources compile again.

A compilation is a function of its sources. The Ambition test process builds
hundreds of Apps from one set of Yarn files, and each App parsed them again:
about 0.9 s per App, the largest single part of an App's setup. A changed file
is a different key, so hot reload still compiles.

Remove this patch when an upstream release can accept a precompiled project or
caches its compilation.
