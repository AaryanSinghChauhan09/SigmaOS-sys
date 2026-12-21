# Changelog

## Unreleased

### Added

- Add syscall-table self-test and call CLI (2026-12-07, `34fab58`)
- Add CONTRIBUTING.md (2026-12-02, `1cf98f7`)
- Add SECURITY.md (2026-12-02, `b348bfa`)
- Add docs directory (2026-12-02, `c94de36`)
- Add CHANGELOG.md (2026-12-02, `ffe61c8`)
- Add AGENTS.md and tools-sigmaos.sh per component standards (2026-12-01, `997b35b`)
- Add .gitignore policy: *.md files moved to Wikis (2026-11-20, `73a92d7`)
- Add README and LICENSE (2026-11-16, `c21f393`)

### Fixed

- syscall handler table errno and capability boundary (2026-12-14, `ec4b37c`)
- Fix selftest expected-error accounting; add is_empty (2026-12-07, `5418bc9`)
- repair/complete COMPONENT.toml description (2026-12-01, `5d53f32`)
- replace phantom Component boilerplate in main.rs with compiling entry (2026-11-17, `fd78dcd`)

### Changed

- Factor selftest case type for clippy type_complexity (2026-12-07, `5411b9c`)
- Normalize license to GPL-3.0-or-later (2026-12-02, `f2229d4`)
- Forbid unsafe code at crate level (2026-12-02, `f67fb04`)
- Update wiki: Standardize format with AAA pattern, principles, architecture (2026-11-22, `5809f49`)
- Remove wiki staging files (docs live in GitHub Wiki) (2026-11-21, `19a555f`)
- Initial wiki content for SigmaOS-SigmaOS-sys component (2026-11-20, `56c6c42`)
- Initial wiki content for SigmaOS-SigmaOS-sys component (2026-11-20, `f05be0c`)
- SigmaOS-sys: syscall dispatch table, ABI errors, capability gates (2026-11-06, `89a5ce1`)
