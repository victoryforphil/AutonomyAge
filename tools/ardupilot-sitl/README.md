# ArduPilot SITL

GitHub Actions publishes the Linux amd64 simulator as
`ghcr.io/victoryforphil/ardupilot-sitl:main`. The workflow also publishes a
`sha-<commit>` tag for the exact AutonomyAge revision. Set
`AUTONOMYAGE_SITL_IMAGE` to a commit tag or digest to select a specific image.

## Run with Docker Compose

From the repository root, pull the image, start SITL, and stop it when done.

```sh
docker compose -f tools/ardupilot-sitl/compose.yaml pull
docker compose -f tools/ardupilot-sitl/compose.yaml up -d
docker compose -f tools/ardupilot-sitl/compose.yaml down
```

The same start and stop commands are available as `./cli.sh sitl up` and
`./cli.sh sitl down`.

For a private package, sign in to `ghcr.io` with your GitHub username and a
personal access token (classic) with `read:packages` and access to the package.
Public packages support anonymous pulls. [GitHub registry authentication](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry#authenticating-to-the-container-registry)

The simulator listens on `127.0.0.1:15760`. Configure the host port with
`AUTONOMYAGE_SITL_PORT`, the starting latitude, longitude, altitude, and heading
with `AUTONOMYAGE_SITL_HOME`, and the simulation speed with
`AUTONOMYAGE_SITL_SPEEDUP`.

## Build from source

```sh
./cli.sh sitl build
AUTONOMYAGE_SITL_IMAGE=autonomyage-sitl:local ./cli.sh sitl up
```

The Dockerfile fetches the pinned ArduPilot revision plus its pinned submodules
and builds ArduCopter SITL. To retrieve the same source checkout, fetch the
revision below and run `git submodule update --init --recursive`. The container
includes the upstream GPLv3 license at `/usr/share/doc/ardupilot-sitl/COPYING`.
[ArduPilot source at the build revision](https://github.com/ArduPilot/ardupilot/tree/2a3dc4b7bf2507120f7378a7b2fde73185e0c325) · [Build recipe](Dockerfile)
