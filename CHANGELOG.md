# Changelog
All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.1](https://github.com/near/near-sandbox-rs/compare/v0.5.0...v0.5.1) - 2026-12-21

### Other

- Update nearcore version to 2.15.3 ([#123](https://github.com/near/near-sandbox-rs/pull/123))

## [0.5.0](https://github.com/near/near-sandbox-rs/compare/v0.4.2...v0.5.0) - 2026-12-07

### Fixed

- surface sandbox init failures and early process exits ([#117](https://github.com/near/near-sandbox-rs/pull/117))

### Other

- note the glibc 2.39 requirement for the prebuilt sandbox ([#118](https://github.com/near/near-sandbox-rs/pull/118))
- default to nearcore 2.15.0 ([#119](https://github.com/near/near-sandbox-rs/pull/119))

## [0.5.0-rc.1](https://github.com/near/near-sandbox-rs/compare/v0.4.2...v0.5.0-rc.1) - 2026-12-05

### Other

- update default sandbox to 2.15.0-rc.1 ([#114](https://github.com/near/near-sandbox-rs/pull/114))

## [0.4.2](https://github.com/near/near-sandbox-rs/compare/v0.4.1...v0.4.2) - 2026-12-05

### Fixed

- send yoctoNEAR amount when patching balance of an unfetched account ([#111](https://github.com/near/near-sandbox-rs/pull/111))
- include the underlying cause in sandbox install errors ([#93](https://github.com/near/near-sandbox-rs/pull/93))

### Other

- clarify initial balance storage staking ([#85](https://github.com/near/near-sandbox-rs/pull/85))

## [0.4.1](https://github.com/near/near-sandbox-rs/compare/v0.4.0...v0.4.1) - 2026-11-12

### Other

- Update nearcore version to 2.14.1 ([#108](https://github.com/near/near-sandbox-rs/pull/108))

## [0.4.0](https://github.com/near/near-sandbox-rs/compare/v0.3.16...v0.4.0) - 2026-10-26

### Fixed

- stop mutating NEAR_SANDBOX_BIN_PATH after downloads ([#96](https://github.com/near/near-sandbox-rs/pull/96))

### Other

- Update nearcore version to 2.14.0 ([#105](https://github.com/near/near-sandbox-rs/pull/105))
- *(ci)* remove yoke_derive pin - it got updated ([#106](https://github.com/near/near-sandbox-rs/pull/106))

## [0.4.0-rc.2](https://github.com/near/near-sandbox-rs/compare/v0.4.0-rc.1...v0.4.0-rc.2) - 2026-10-14

### Added

- default the sandbox to nearcore 2.14.0-rc.4 ([#102](https://github.com/near/near-sandbox-rs/pull/102))

## [0.4.0-rc.1](https://github.com/near/near-sandbox-rs/compare/v0.3.16...v0.4.0-rc.1) - 2026-09-23

### Added

- default the sandbox to nearcore 2.14.0-rc.2 ([#97](https://github.com/near/near-sandbox-rs/pull/97))

## [0.3.16](https://github.com/near/near-sandbox-rs/compare/v0.3.15...v0.3.16) - 2026-09-04

### Other

- Update nearcore version to 2.13.4 ([#94](https://github.com/near/near-sandbox-rs/pull/94))

## [0.3.15](https://github.com/near/near-sandbox-rs/compare/v0.3.14...v0.3.15) - 2026-08-05

### Other

- Update nearcore version to 2.13.3 ([#91](https://github.com/near/near-sandbox-rs/pull/91))
- update runners and use nearprotocol-ci for PRs ([#90](https://github.com/near/near-sandbox-rs/pull/90))

## [0.3.14](https://github.com/near/near-sandbox-rs/compare/v0.3.13...v0.3.14) - 2026-07-28

### Other

- Update nearcore version to 2.13.2 ([#88](https://github.com/near/near-sandbox-rs/pull/88))

## [0.3.13](https://github.com/near/near-sandbox-rs/compare/v0.3.12...v0.3.13) - 2026-07-20

### Other

- update nearcore version to 2.13.1 ([#81](https://github.com/near/near-sandbox-rs/pull/81))

## [0.3.12](https://github.com/near/near-sandbox-rs/compare/v0.3.11...v0.3.12) - 2026-07-09

### Added

- default sandbox to nearcore 2.13.0 (protocol 86) ([#78](https://github.com/near/near-sandbox-rs/pull/78), [#80](https://github.com/near/near-sandbox-rs/pull/80))

### Other

- use nearprotocol-ci bot token for release-plz ([#76](https://github.com/near/near-sandbox-rs/pull/76))

## [0.3.11](https://github.com/near/near-sandbox-rs/compare/v0.3.10...v0.3.11) - 2026-06-03

### Other

- update nearcore version to 2.12.0 ([#74](https://github.com/near/near-sandbox-rs/pull/74))

## [0.3.10](https://github.com/near/near-sandbox-rs/compare/v0.3.9...v0.3.10) - 2026-04-21

### Other

- Update nearcore version to 2.11.1 ([#71](https://github.com/near/near-sandbox-rs/pull/71))

## [0.3.9](https://github.com/near/near-sandbox-rs/compare/v0.3.8...v0.3.9) - 2026-04-01

### Other

- add fast_forward height mismatch regression test ([#54](https://github.com/near/near-sandbox-rs/pull/54))
- Update nearcore version to 2.11.0 ([#69](https://github.com/near/near-sandbox-rs/pull/69))

## [0.3.8](https://github.com/near/near-sandbox-rs/compare/v0.3.7...v0.3.8) - 2026-03-09

### Added

- reduced number of dependencies ([#66](https://github.com/near/near-sandbox-rs/pull/66))

### Other

- Update nearcore version to 2.10.7 ([#68](https://github.com/near/near-sandbox-rs/pull/68))

## [0.3.7](https://github.com/near/near-sandbox-rs/compare/v0.3.6...v0.3.7) - 2026-02-28

### Fixed

- pin deflate64 < 0.1.11 to preserve MSRV 1.86 compatibility ([#64](https://github.com/near/near-sandbox-rs/pull/64))

## [0.3.6](https://github.com/near/near-sandbox-rs/compare/v0.3.5...v0.3.6) - 2026-02-05

### Fixed

- proper sandbox and RocksDB cleanup ([#60](https://github.com/near/near-sandbox-rs/pull/60))

### Other

- upgrade actions and improve caching ([#53](https://github.com/near/near-sandbox-rs/pull/53))
- Update nearcore version to 2.10.5 ([#56](https://github.com/near/near-sandbox-rs/pull/56))
- add comprehensive logging documentation ([#52](https://github.com/near/near-sandbox-rs/pull/52))

## [0.3.5](https://github.com/near/near-sandbox-rs/compare/v0.3.4...v0.3.5) - 2026-01-16

### Other

- Update nearcore version to 2.10.4 ([#50](https://github.com/near/near-sandbox-rs/pull/50))
- added DevEx to CODEOWNERS ([#48](https://github.com/near/near-sandbox-rs/pull/48))
- Update nearcore version to 2.10.3 ([#46](https://github.com/near/near-sandbox-rs/pull/46))

## [0.3.4](https://github.com/near/near-sandbox-rs/compare/v0.3.3...v0.3.4) - 2025-12-13

### Fixed

- kill near-sandbox process on drop ([#44](https://github.com/near/near-sandbox-rs/pull/44))

## [0.3.3](https://github.com/near/near-sandbox-rs/compare/v0.3.2...v0.3.3) - 2025-12-12

### Fixed

- Improved available port selection during sandbox startup, so you should not see "port is already in use" anymore ([#40](https://github.com/near/near-sandbox-rs/pull/40))

### Other

- Update nearcore version to 2.10.2 ([#41](https://github.com/near/near-sandbox-rs/pull/41))

## [0.3.2](https://github.com/near/near-sandbox-rs/compare/v0.3.1...v0.3.2) - 2025-12-04

### Other

- update nearcore version to 2.10.1 ([#38](https://github.com/near/near-sandbox-rs/pull/38))

## [0.3.1](https://github.com/near/near-sandbox-rs/compare/v0.3.0...v0.3.1) - 2025-12-02

### Added

- intall sandbox ([#36](https://github.com/near/near-sandbox-rs/pull/36))

## [0.3.0](https://github.com/near/near-sandbox-rs/compare/v0.2.3...v0.3.0) - 2025-12-02

### Other

- [**breaking**] updated near-account-id to v2 ([#35](https://github.com/near/near-sandbox-rs/pull/35))
- updated nearcore version to 2.10.0 ([#33](https://github.com/near/near-sandbox-rs/pull/33))

## [0.2.3](https://github.com/near/near-sandbox-rs/compare/v0.2.2...v0.2.3) - 2025-11-30

### Added

- Enabled support for arm64 Linux target ([#31](https://github.com/near/near-sandbox-rs/pull/31))

## [0.2.2](https://github.com/near/near-sandbox-rs/compare/v0.2.1...v0.2.2) - 2025-11-18

### Added

- introduced sandbox rpc calls for state-patching and network fast forwarding ([#18](https://github.com/near/near-sandbox-rs/pull/18))

### Other

- remove reqwest and disable default features ([#29](https://github.com/near/near-sandbox-rs/pull/29))
- Update nearcore version to 2.9.0 ([#20](https://github.com/near/near-sandbox-rs/pull/20))

## [0.2.1](https://github.com/near/near-sandbox-rs/compare/v0.2.0...v0.2.1) - 2025-10-27

### Fixed

- Upgraded dependencies (+ avoid `home` crate as it is not ment for usage outside of cargo) ([#23](https://github.com/near/near-sandbox-rs/pull/23))

### Other

- update nearcore version to 2.8.0 ([#17](https://github.com/near/near-sandbox-rs/pull/17))
- fixed compilation with resolver=3 edition=2024 ([#14](https://github.com/near/near-sandbox-rs/pull/14))
- Update repository url in Cargo.toml ([#12](https://github.com/near/near-sandbox-rs/pull/12))

## [0.2.0](https://github.com/near/near-sandbox-rs/compare/v0.1.0...v0.2.0) - 2025-07-18

### Fixed

- `generate` feature didn't compile ([#10](https://github.com/near/near-sandbox-rs/pull/10))

### Other

- removing unneeded legacy code ([#7](https://github.com/near/near-sandbox-rs/pull/7))
- Updated one left-over reference to the old near-sandbox-utils in README.md
- Renamed `near-sandbox-utils` references to `near-sandbox` in README.md

## [0.15.0](https://github.com/near/near-sandbox/compare/v0.14.0...v0.15.0) - 2025-05-12

### Other

- [**breaking**] updates near-sandbox to nearcore 2.6.2 ([#112](https://github.com/near/near-sandbox/pull/112))

## [0.14.0](https://github.com/near/near-sandbox/compare/v0.13.0...v0.14.0) - 2025-03-14

### Other

- [**breaking**] updates near-sandbox to nearcore 2.5.0 ([#109](https://github.com/near/near-sandbox/pull/109))

## [0.13.0](https://github.com/near/near-sandbox/compare/v0.12.0...v0.13.0) - 2024-12-17

### Other

- [**breaking**] updates near-sandbox to nearcore 2.4.0 (#106)

## [0.12.0](https://github.com/near/near-sandbox/compare/v0.11.0...v0.12.0) - 2024-11-15

### Other

- Updated near-sandbox version to 2.3.1 version ([#103](https://github.com/near/near-sandbox/pull/103))

## [0.11.0](https://github.com/near/near-sandbox/compare/v0.10.0...v0.11.0) - 2024-09-06

### Other
- Updates near-sandbox to 2.1.1 ([#93](https://github.com/near/near-sandbox/pull/93))

## [0.10.0](https://github.com/near/near-sandbox/compare/v0.9.0...v0.10.0) - 2024-08-15

### Other
- [**breaking**] updated neard to 2.0.0 ([#88](https://github.com/near/near-sandbox/pull/88))

## [0.9.0](https://github.com/near/near-sandbox/compare/v0.8.0...v0.9.0) - 2024-07-05

### Added
- Avoid different versions of near-sandbox binaries collision ([#72](https://github.com/near/near-sandbox/pull/72))

### Other
- Updated the default neard version to 1.40.0 ([#85](https://github.com/near/near-sandbox/pull/85))

## [0.8.0](https://github.com/near/near-sandbox/compare/v0.7.0...v0.8.0) - 2024-06-11

### Added
- Update default nearcore version to v1.38.0 ([#81](https://github.com/near/near-sandbox/pull/81))

## [0.7.0](https://github.com/near/near-sandbox/compare/v0.6.3...v0.7.0) - 2023-10-04

### Added
- use tokio instead of async-process as dependants use tokio runtime anyway ([#68](https://github.com/near/near-sandbox/pull/68))

### Fixed
- pin async-process crate ([#66](https://github.com/near/near-sandbox/pull/66))

### Other
- use SANDBOX_ARTIFACT_URL ([#74](https://github.com/near/near-sandbox/pull/74))

## [0.6.3](https://github.com/near/sandbox/compare/v0.6.2...v0.6.3) - 2023-09-30

### Added
- Expose DEFAULT_NEAR_SANDBOX_VERSION const
- run sandbox instance with --fast flag ([#56](https://github.com/near/sandbox/pull/56))
- Allow to specify verion of neard-sandbox ([#63](https://github.com/near/sandbox/pull/63))

### Other
- Fixed linting warnings
- point nearcore to latest mainnet release 1.35.0 ([#61](https://github.com/near/sandbox/pull/61))
- Update crate/Cargo.toml
- update dependencies
