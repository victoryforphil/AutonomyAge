---
title: Python packages and container distributions
type: design
status: active
tags:
  - release
  - packaging
---

# Python packages and container distributions

Use GitHub Actions to build both sets of artifacts. Publish approved Python
distributions to PyPI and reusable container images to GitHub Container Registry.

| Artifact | Host | Trigger | Consumer reference |
| --- | --- | --- | --- |
| Python wheel and source distribution | PyPI | Merge a reviewed Python release PR | `pip install ash-config==<version>` |
| ArduPilot SITL image | GHCR | Merge a change to the image definition or run the image workflow on `main` | `ghcr.io/victoryforphil/ardupilot-sitl:main` |

## Python rollout

1. Start with `ash-config` once the reusable Ash Python workspace is ready
   for public distribution. It builds a pure Python wheel with one external
   runtime dependency, PyYAML. Confirm the license and the PyPI name before
   removing its private classifier. Both `ash-config` and `ash-dir` returned
   404 from PyPI and TestPyPI during the name check. A pending publisher
   does not reserve the name. [Pending Trusted Publishers](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/)
2. Add an explicit package allowlist and a release PR with the selected
   package version, changelog, and updated `uv.lock`. Start with a
   manual release PR for the one pilot package. Automate patch selection
   when multiple Python packages need it.
3. Build the wheel and source distribution once with `uv build --no-sources`.
   Install the wheel in a fresh environment and run an import and config
   override smoke test. Upload the checked artifacts from that job and
   download those same files in the publishing job. The local
   `ash-config` wheel and clean install passed this check on Python 3.12.
4. Rehearse on TestPyPI if an index upload is useful. Set up a pending
   Trusted Publisher for the workflow and environment on the target index.
   Publish from a GitHub job with `id-token: write` and the PyPA publishing
   action. The publishing job consumes the built files with no build steps.
   [PyPI publishing workflow](https://docs.pypi.org/trusted-publishers/using-a-publisher/)

Publish the reusable helpers one at a time. Review the dependencies for
packages such as QuadLink before enrolling them.

## Container rollout

1. Publish SITL first. Use one native Linux amd64 build with a dedicated
   BuildKit cache. Reuse an existing commit image on a rerun. The build
   workflow only runs for relevant changes and manual dispatch. [Issue #66](https://github.com/victoryforphil/AutonomyAge/issues/66)
2. Push the commit tag, pull it with Compose, start the container, and
   verify a MAVLink frame on the configured local socket. Advance
   `:main` after that check. Use the image digest when pinning deployments.
3. Use the workflow's `GITHUB_TOKEN` with `packages: write`. Link the
   image to its source repository and Git revision with OCI labels. The
   first package is private by default, so document authenticated pulls.
   Public image visibility allows anonymous pulls. [GitHub Container Registry](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry)
4. Include the upstream license in the runtime image and link the pinned
   upstream source revision and build recipe. [ArduPilot GPLv3](https://ardupilot.org/dev/docs/license-gplv3.html)

For future images, give each independently deployable tool its own image
name and build path filter. Reuse commit tags and the cached build pattern.
