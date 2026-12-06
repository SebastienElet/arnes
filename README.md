# Arnes

Read-only configuration verification for Claude, Codex and Cursor.
Prepared locally for `@sebastienelet/arnes@0.0.3`; no registry release is qualified yet.

| Capability | Owner / public command |
| --- | --- |
| Read-only verification | `@sebastienelet/arnes`: `arnes doctor` |
| Configuration installation, links and hook activation | Your dotfiles manager |
| Configuration export | `@sebastienelet/arnes`: `arnes export` |
| Capture, outcomes, feedback and reports | `@sebastienelet/agent-measure`: `agent-measure` |
| Evaluation, validation and comparison | `@sebastienelet/agent-experiments`: `agent-experiments` |
| Instruction injection | `@sebastienelet/agent-skills`: `output-discipline-hook`, prepared by its owner |

Use Bun 1.4.3 to acquire the exact published version once available. macOS ARM64 and
Linux x64 glibc are the intended native targets; other targets are rejected. Installation
only acquires the tool. Your dotfiles manager installs configuration and activates hooks.
Arnes never installs, migrates, removes or repairs harness configuration. The former
`sync` and `setup hooks` commands have been removed; migrate their callers to your
dotfiles manager.

The manifest defaults to `$HOME/.arnes.yaml`; `ARNES_MANIFEST` selects an absolute YAML
manifest. Without explicit roots, doctor resolves the manifest's symlinks and searches its
parent directories for the nearest `.git` directory or file. The working directory must be
that checkout root. For example, `~/.arnes.yaml` → `~/.dotfiles/home/.arnes.yaml` identifies
`~/.dotfiles`; running from `~` requires an explicit root. If the manifest cannot be resolved,
no checkout is found, or the working directory differs, doctor exits 2 with the search
location and root overrides before inspecting resources. It keeps project diagnostics
bound to the selected repository rather than silently switching them to the sources checkout.

`ARNES_REPOSITORY_ROOT` selects an existing absolute configuration/resource
directory. `ARNES_SOURCE_ROOT` separately selects the existing absolute user instruction/skill
deployment root; it defaults to the repository root. When only `ARNES_SOURCE_ROOT` is set,
the configuration/resource root remains the working directory. Set both roots for a wholly
independent source bundle, including sources outside Git. Explicit roots bypass checkout
discovery. See `examples/manifest.yaml` for an empty configuration and `--help` for resource
commands. Existing manifest schema 1 is retained.

`arnes export --sources export.json` exports an explicit JSON object mapping relative
file paths to `instructions`, `commands-rules`, `skills`, `hooks-routing` or `services`.
`--check` detects drift. Sources must remain inside the supplied root; ignored, sensitive,
non-regular and hardlinked sources are refused. Name-based secret detection is limited.
Exports write only into `.harness-export` under `ARNES_REPOSITORY_ROOT` (the working
directory by default), including temporary files. Existing export files are replaced,
obsolete artifacts are removed, and links are never followed when writing artifacts.
Replacement is atomic per file; rerun an interrupted export to complete the snapshot.
`--check` never writes. Git inspection disables fsmonitor, traces and index refresh;
it does not run status or content filters. Repository cleanliness is recorded as
`not-inspected`; source hashes still detect export drift. Creating
the export directory updates its parent directory entry; source and harness files
remain untouched. The old harness layout remains available when `--sources` is omitted,
for compatibility with existing exports.

Measurement hooks invoke `~/.local/bin/agent-measure hook --agent …`. The optional
output-discipline hook invokes `~/.local/bin/output-discipline-hook`, owned with its
skill by agent-skills. Arnes does not ship that injector. Acquisition and activation of
these companions remain separate and belong to your dotfiles manager. `doctor hooks`
reports missing executables, absent declared hooks and undeclared or legacy handlers
(including old `arnes measure hook` commands). It never executes or rewrites them.
`doctor` exits 2 on invalid or unreadable input, 1 on drift, and 0 otherwise.

`arnes doctor` shows a verdict, state totals and a bar per resource. Bars count
diagnostics; the legend identifies each state without color. Large counts share a
common scale, rounding each state's segment up. Findings follow the dashboard;
`-v` also shows healthy diagnostics. `--agent` and `--scope` filter the entire view.
Use `--color never` for plain output or `--format json` for the diagnostic array.
Warnings and unsupported checks do not change the exit code.

Human `doctor` output shows a compliance score beside the verdict. The aggregate
dashboard keeps its verdict; resource and repository checks show a summary below
their findings:

```text
Verdict: DRIFT DETECTED · Score: 90/100 [#########-] · 9 conforming / 10 applicable controls
Unsupported controls: 0 (excluded)
```

A **control** is one resource family represented in the selected diagnostics:
`manifest`, `config`, `instructions`, `skills`, `prompts`, `commands`, `rules`,
`hooks`, `mcp` or `statusline`. Each family has equal weight, regardless of how many
agents, entries or diagnostics it contains. The score therefore measures family
conformity, rather than individual findings. A family applies if it emits at least
one supported diagnostic. A family with only `unsupported` diagnostics is counted
separately and excluded. In a partially supported family, unsupported diagnostics
remain visible; the supported results determine conformity.

A control conforms only when all its supported diagnostics are `healthy`.
Warnings reduce the score while retaining their non-blocking exit status. For
example, if only manifest, config and skills apply, healthy manifest and config
plus three skill drifts give **66/100** (2 of 3 controls). One skill drift gives the
same score. Replacing those drifts with one warning still gives 66/100 and exit 0.
Without unsupported diagnostics, the dashboard verdict is `WARNINGS`; otherwise
it remains `INCOMPLETE`. Drift keeps verdict `DRIFT DETECTED` and exit 1 even at
90/100. Resource summaries use the lowercase diagnostic state.

The score is `floor(100 × conforming / applicable)`; the ten-cell bar fills one cell
per complete ten points. With no applicable controls, the score is unavailable.
Any `error` diagnostic conservatively makes the score unavailable as an incomplete
verification, with exit 2; counts then describe only observed controls. The reason
and diagnostics remain visible. A `Scope:` line identifies resource, agent, scope,
repository path and `--local` selections when supplied. Existing section headings
retain the effective default scopes. JSON output remains the diagnostic array.

Contribute with Rust 1.98.1, Bun 1.4.3 and Git: `bun install --frozen-lockfile`,
`cargo test --locked`, `bun run build`, `bun test tests/launcher.test.mjs`.
Native packages carry executable SHA-256 and source revision in `BUILD.json`.
The manual publish workflow requires configured npm trusted publishers (OIDC) for all
three packages and runs `npm publish --provenance` only in CI. Publish native variants
before the entry package. Inspect registry state before resuming a partial publication.
