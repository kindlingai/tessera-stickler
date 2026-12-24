# Stickler

This is a set of checks and pre-commit hooks for `tessera` that help keep agentic
work on track.

## Updating

`stickler` depends on `tessera` and vice-versa. `stickler` updates should always
track reasonably recent versions of `tessera`.

## Fallback runners

`pick-runner.yml` is a reusable workflow. It picks your self-hosted labels when
one of those runners is idle, and the fallback labels when none is.

```yaml
jobs:
  pick:
    uses: kindlingai/tessera-stickler/.github/workflows/pick-runner.yml@<release commit>
    with:
      runner-prefix: gha-orchard-macos-arm64-
      preferred: '{"group": "build-pool", "labels": ["macos", "arm64"]}'
      fallback: macos-26
    secrets:
      CI_GATE_APP_ID: ${{ secrets.CI_GATE_APP_ID }}
      CI_GATE_APP_PRIVATE_KEY: ${{ secrets.CI_GATE_APP_PRIVATE_KEY }}

  build:
    needs: pick
    runs-on: ${{ fromJSON(needs.pick.outputs.runs-on) }}
```

- The secrets belong to the `kindling-ci-manager` App. Without them every job
  uses the fallback. Private repositories do not get our organization secrets
  on GitHub's free plan, so set both as secrets of the repository there.
- The repository needs access to the runner group of the preferred labels.
- Name the group too. Labels alone also match any runner somebody registered on
  the repository itself.
- It works for pools that keep idle runners online. A pool that starts runners
  only when a job arrives never looks idle, so it always gets the fallback.
- A runner can be taken between the check and the build. That build then waits
  in the queue.

<!-- crate table -->
<table>
<tr><th>Folder</th><th>Crate</th><th>Description</th></tr>
<tr><td colspan="3"><a href="crates"><b>crates/</b></a></td></tr>
<tr><td>&emsp;<a href="crates/check">check/</a></td><td>stickler-check</td><td>Runs the style checks, for the terminal or one PR comment</td></tr>
<tr><td>&emsp;<a href="crates/findings">findings/</a></td><td>stickler-findings</td><td>The JSON each check writes, for stickler to render</td></tr>
<tr><td>&emsp;<a href="crates/lint">lint/</a></td><td>stickler-lint</td><td>The repository's code-shape rules, run by CI and the pre-commit hook</td></tr>
<tr><td>&emsp;<a href="crates/maps">maps/</a></td><td>stickler-maps</td><td>Checks task maps: ordered verb steps over code references</td></tr>
<tr><td>&emsp;<a href="crates/shape">shape/</a></td><td>stickler-shape</td><td>Line shapes, with names, numbers and strings collapsed, and merge conflicts</td></tr>
<tr><td>&emsp;<a href="crates/simcheck">simcheck/</a></td><td>stickler-simcheck</td><td>Fails on near-copies of code, found with EmbeddingGemma 2 embeddings</td></tr>
<tr><td>&emsp;<a href="crates/stickler">stickler/</a></td><td>stickler</td><td>Code-shape, prose-style and near-copy checks for tessera</td></tr>
<tr><td>&emsp;<a href="crates/style">style/</a></td><td>stickler-style</td><td>Comment and prose style rules, as part-of-speech patterns</td></tr>
</table>
