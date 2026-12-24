# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.0.2](https://github.com/victoryforphil/AutonomyAge/releases/tag/vs-logging-v0.0.2) - 2026-12-23

### Added

- Add console-only stdout and stderr, caller-specified file destinations, and configurable filtering and formatting.
- Gate file output and its dependencies behind the default-enabled `file` Cargo feature.

## [0.0.1](https://github.com/victoryforphil/AutonomyAge/releases/tag/vs-logging-v0.0.1) - 2026-12-23

### Added

- Install process-wide tracing with console output and buffered file logs.
- Configure filters and file destinations through the environment.
- Forward events from the `log` facade through the default feature.
