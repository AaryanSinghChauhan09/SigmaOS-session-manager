# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### Added
- Tracing integration with `SIGMAOS_LOG` environment variable for debug/trace logging
- Comprehensive CI/CD pipeline: fmt, clippy, build, test, and audit checks with pinned action SHAs
- Complete wiki documentation for session-manager component and all 4 session types
- Cross-references in COMPONENT.toml for session-manager dependencies
- Explicit `#![forbid(unsafe_code)]` at crate root to prevent unsafe code

### Changed
- Replaced log/env_logger with tracing for structured logging
- Enhanced wiki with real session-manager content replacing placeholders
- Improved test coverage and documentation for session lifecycle state machine

### Fixed
- Ensure atomic file operations in Session::save() prevent corruption
- Validate state transitions before applying in SigmaSession

## 0.1.0 - 2026-01-02

### Added
- Initial implementation of SigmaOS-session-manager component
- Session state machine with 4 states: Active, Locked, Suspended, LoggedOut
- Core Session struct with encode/decode, app tracking, and atomic file I/O
- SigmaSession multi-user session manager with filtering by user/type/state
- SigmaSessionManager for low-level session type handling (Wayland/X11/TTY)
- Support for 4 desktop session types: Hyprland, Sway, i3, KDE Plasma
- Configuration management via TOML
- 20+ unit tests covering session lifecycle, state transitions, and serialization
- Error types for all failure scenarios: BadTransition, Malformed, Io
