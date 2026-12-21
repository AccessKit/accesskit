# Changelog

## [0.11.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.10.0...accesskit_android-v0.11.0) (2026-12-21)


### Features

* Expose spelling and grammar errors on all platforms ([af860fa](https://github.com/AccessKit/accesskit/commit/af860fad8cdd24c53a92d7d12cb10db193beee7e))
* Expose text attributes on mobile ([#894](https://github.com/AccessKit/accesskit/issues/894)) ([f01bd07](https://github.com/AccessKit/accesskit/commit/f01bd07c9155eb85a1f2191af244ef32a2f5ffb4))


### Bug Fixes

* Don't make the root window a focus stop on Android ([#922](https://github.com/AccessKit/accesskit/issues/922)) ([e3d1bcf](https://github.com/AccessKit/accesskit/commit/e3d1bcfb7e71853f182666d8bd9d8c4cdc0bad63))
* Don't skip words when moving backward on Android ([#895](https://github.com/AccessKit/accesskit/issues/895)) ([06b131b](https://github.com/AccessKit/accesskit/commit/06b131b7cd899af5683ee015ed9636aa0cb4a0a8))
* Update minimum supported Rust version to 1.89 ([#914](https://github.com/AccessKit/accesskit/issues/914)) ([f476f6b](https://github.com/AccessKit/accesskit/commit/f476f6b1c1856950c6f9b80a00f7d197dca47c1e))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.39.3 to 0.40.0

## [0.10.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.9.1...accesskit_android-v0.10.0) (2026-12-06)


### ⚠ BREAKING CHANGES

* Update jni to 0.22

### deps

* Update jni to 0.22 ([93c9a5d](https://github.com/AccessKit/accesskit/commit/93c9a5dc7d3c168a296ecafc01e4d00abaad9535))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.39.2 to 0.39.3

## [0.9.1](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.9.0...accesskit_android-v0.9.1) (2026-10-25)


### Bug Fixes

* Avoid disclosing the content of password inputs ([#841](https://github.com/AccessKit/accesskit/issues/841)) ([d62a496](https://github.com/AccessKit/accesskit/commit/d62a49614ffbb0d85ce2d34e0340df711eb86e46))
* Fix a crash when typing into an empty field on Android ([#813](https://github.com/AccessKit/accesskit/issues/813)) ([115887d](https://github.com/AccessKit/accesskit/commit/115887d84f0254cfcad1d9a79d93bba1fde79e75))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.25.1 to 0.25.2
    * accesskit_consumer bumped from 0.39.1 to 0.39.2

## [0.9.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.8.0...accesskit_android-v0.9.0) (2026-09-25)


### Features

* Support adjusting sliders on Android ([#807](https://github.com/AccessKit/accesskit/issues/807)) ([d5abbd7](https://github.com/AccessKit/accesskit/commit/d5abbd7ddc123b9c4255237a17903fa357f76a16))
* Support live regions on Android ([#795](https://github.com/AccessKit/accesskit/issues/795)) ([c978212](https://github.com/AccessKit/accesskit/commit/c978212671e028175113ea92b987e62ed4be532d))


### Bug Fixes

* Don't raise events if Android accessibility gets disabled ([#803](https://github.com/AccessKit/accesskit/issues/803)) ([c4e9eeb](https://github.com/AccessKit/accesskit/commit/c4e9eebcf3f1f3248e58f12e67f51d2ace91e895))
* Don't try raising Android events on a detached host view ([#800](https://github.com/AccessKit/accesskit/issues/800)) ([4897f13](https://github.com/AccessKit/accesskit/commit/4897f1325fad0217c99a80bf772e22266fc203b4))
* Ignore text selection actions for a dead node on Android ([#799](https://github.com/AccessKit/accesskit/issues/799)) ([d8b3e1f](https://github.com/AccessKit/accesskit/commit/d8b3e1f964fda0f3c8cb63910c23e21cac4cba05))
* Make the Android injecting adapter usable from any thread ([#796](https://github.com/AccessKit/accesskit/issues/796)) ([2d37724](https://github.com/AccessKit/accesskit/commit/2d377245a64b7af4250665f54e5b62cba9815b8a))
* Use an integer range type on Android when applicable ([#806](https://github.com/AccessKit/accesskit/issues/806)) ([a63f202](https://github.com/AccessKit/accesskit/commit/a63f20222f37dc41b6542553b9d1ac5ae700bdf9))


### Performance Improvements

* Only return QueuedEvents when needed on Android ([#798](https://github.com/AccessKit/accesskit/issues/798)) ([8b751e7](https://github.com/AccessKit/accesskit/commit/8b751e7069864f75188c7626db68d633cb6c2ad9))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.25.0 to 0.25.1
    * accesskit_consumer bumped from 0.39.0 to 0.39.1

## [0.8.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.7.5...accesskit_android-v0.8.0) (2026-08-29)


### Features

* Add html_id node property ([#776](https://github.com/AccessKit/accesskit/issues/776)) ([5332ac0](https://github.com/AccessKit/accesskit/commit/5332ac0927b7fb78eff6b8b68c21ef4c801aae7c))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.24.1 to 0.25.0
    * accesskit_consumer bumped from 0.38.0 to 0.39.0

## [0.7.5](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.7.4...accesskit_android-v0.7.5) (2026-07-14)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.37.0 to 0.38.0

## [0.7.4](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.7.3...accesskit_android-v0.7.4) (2026-06-12)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.24.0 to 0.24.1
    * accesskit_consumer bumped from 0.36.0 to 0.37.0

## [0.7.3](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.7.2...accesskit_android-v0.7.3) (2026-05-11)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.35.0 to 0.36.0

## [0.7.2](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.7.1...accesskit_android-v0.7.2) (2026-03-04)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.34.0 to 0.35.0

## [0.7.1](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.7.0...accesskit_android-v0.7.1) (2026-02-25)


### Bug Fixes

* Don't report selected state when toggled on Android ([#689](https://github.com/AccessKit/accesskit/issues/689)) ([8392850](https://github.com/AccessKit/accesskit/commit/8392850941d0ca9e4d38b23e7fc7a1cb281efaae))
* Populate range info on Android ([#686](https://github.com/AccessKit/accesskit/issues/686)) ([6146089](https://github.com/AccessKit/accesskit/commit/61460894044b0ad85a3028b12b756be4ab99ec5a))

## [0.7.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.6.1...accesskit_android-v0.7.0) (2026-02-01)


### ⚠ BREAKING CHANGES

* Update minimum supported Rust version to 1.85 ([#683](https://github.com/AccessKit/accesskit/issues/683))

### Bug Fixes

* Update minimum supported Rust version to 1.85 ([#683](https://github.com/AccessKit/accesskit/issues/683)) ([f8c22cb](https://github.com/AccessKit/accesskit/commit/f8c22cbb53ce6b1859adeff3c0b7154ad9e1f25e))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.23.0 to 0.24.0
    * accesskit_consumer bumped from 0.33.1 to 0.34.0

## [0.6.1](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.6.0...accesskit_android-v0.6.1) (2026-01-18)


### Bug Fixes

* Use proper bundle key for Android URL property ([#679](https://github.com/AccessKit/accesskit/issues/679)) ([98f9342](https://github.com/AccessKit/accesskit/commit/98f9342a420df32c18d567dc7c4ea2522b241ec9))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.33.0 to 0.33.1

## [0.6.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.5.0...accesskit_android-v0.6.0) (2026-01-15)


### ⚠ BREAKING CHANGES

* Multiple tree support ([#655](https://github.com/AccessKit/accesskit/issues/655))

### Features

* Implement the `url` property ([#669](https://github.com/AccessKit/accesskit/issues/669)) ([6202e63](https://github.com/AccessKit/accesskit/commit/6202e63c667e73216a306b3dd45ff25c364a4f45))
* Multiple tree support ([#655](https://github.com/AccessKit/accesskit/issues/655)) ([c16eb80](https://github.com/AccessKit/accesskit/commit/c16eb80c49d14f39e8a7defb1694bf22b8ceed6f))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.22.0 to 0.23.0
    * accesskit_consumer bumped from 0.32.0 to 0.33.0

## [0.5.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.4.2...accesskit_android-v0.5.0) (2025-12-23)


### ⚠ BREAKING CHANGES

* Drop deprecated roles ([#642](https://github.com/AccessKit/accesskit/issues/642))
* Infrastructure for supporting text formatting changes ([#626](https://github.com/AccessKit/accesskit/issues/626))

### Features

* Add GridCell role ([#643](https://github.com/AccessKit/accesskit/issues/643)) ([1e5abca](https://github.com/AccessKit/accesskit/commit/1e5abca737d1ee942c0804fec2c06d3cb08faa94))
* Implement BrailleLabel and BrailleRoleDescription roles ([#638](https://github.com/AccessKit/accesskit/issues/638)) ([0fdcebb](https://github.com/AccessKit/accesskit/commit/0fdcebb55e308e039ec99fbc31e94e8087a69f2d))


### Code Refactoring

* Drop deprecated roles ([#642](https://github.com/AccessKit/accesskit/issues/642)) ([4d46c27](https://github.com/AccessKit/accesskit/commit/4d46c2740631c5fe4f057707b949d12b26931d0b))
* Infrastructure for supporting text formatting changes ([#626](https://github.com/AccessKit/accesskit/issues/626)) ([ea23ec4](https://github.com/AccessKit/accesskit/commit/ea23ec424c7dbb8841e03d71b6a15b74264850a9))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.21.1 to 0.22.0
    * accesskit_consumer bumped from 0.31.0 to 0.32.0

## [0.4.2](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.4.1...accesskit_android-v0.4.2) (2025-10-20)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.30.1 to 0.31.0

## [0.4.1](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.4.0...accesskit_android-v0.4.1) (2025-10-02)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.21.0 to 0.21.1
    * accesskit_consumer bumped from 0.30.0 to 0.30.1

## [0.4.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.3.0...accesskit_android-v0.4.0) (2025-07-16)


### Features

* Let parents declare actions supported on their children ([#593](https://github.com/AccessKit/accesskit/issues/593)) ([70b534b](https://github.com/AccessKit/accesskit/commit/70b534bed168a84b84cc35199588aa8ab784fb43))
* Scrolling on Android ([#586](https://github.com/AccessKit/accesskit/issues/586)) ([62f193a](https://github.com/AccessKit/accesskit/commit/62f193a50e6c11c6726629410548244e486ce940))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.20.0 to 0.21.0
    * accesskit_consumer bumped from 0.29.0 to 0.30.0

## [0.3.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.2.0...accesskit_android-v0.3.0) (2025-06-26)


### ⚠ BREAKING CHANGES

* Force a semver-breaking release ([#589](https://github.com/AccessKit/accesskit/issues/589))

### Bug Fixes

* Force a semver-breaking release ([#589](https://github.com/AccessKit/accesskit/issues/589)) ([2887cdd](https://github.com/AccessKit/accesskit/commit/2887cddde817ba3851688068d8d10de5cef7c624))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.19.0 to 0.20.0
    * accesskit_consumer bumped from 0.28.0 to 0.29.0

## [0.2.0](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.1.1...accesskit_android-v0.2.0) (2025-05-06)


### ⚠ BREAKING CHANGES

* Simplify the core Android adapter API ([#558](https://github.com/AccessKit/accesskit/issues/558))
* Use the queued-events pattern in the Android adapter ([#555](https://github.com/AccessKit/accesskit/issues/555))
* Drop redundant `HasPopup::True` ([#550](https://github.com/AccessKit/accesskit/issues/550))

### Bug Fixes

* Fix Android adapter after dropping `FrozenNode` ([#553](https://github.com/AccessKit/accesskit/issues/553)) ([735cb7e](https://github.com/AccessKit/accesskit/commit/735cb7e292b87e7660586a924954689e4894dcea))
* Return text content from multiline inputs ([#552](https://github.com/AccessKit/accesskit/issues/552)) ([4b74090](https://github.com/AccessKit/accesskit/commit/4b74090dc0b848747296b4a66d3bbe3cef96fc56))


### Code Refactoring

* Drop redundant `HasPopup::True` ([#550](https://github.com/AccessKit/accesskit/issues/550)) ([56abf17](https://github.com/AccessKit/accesskit/commit/56abf17356e4c7f13f64aaeaca6a63c8f7ede553))
* Simplify the core Android adapter API ([#558](https://github.com/AccessKit/accesskit/issues/558)) ([7ac5911](https://github.com/AccessKit/accesskit/commit/7ac5911b11f3d6b8b777b91e6476e7073f6b0e4a))
* Use the queued-events pattern in the Android adapter ([#555](https://github.com/AccessKit/accesskit/issues/555)) ([0316518](https://github.com/AccessKit/accesskit/commit/0316518b94cf1bc9755e67f0cf48e37c096975fa))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.18.0 to 0.19.0
    * accesskit_consumer bumped from 0.27.0 to 0.28.0

## [0.1.1](https://github.com/AccessKit/accesskit/compare/accesskit_android-v0.1.0...accesskit_android-v0.1.1) (2025-03-17)


### Bug Fixes

* Eliminate the dependency on `paste` ([#528](https://github.com/AccessKit/accesskit/issues/528)) ([4aef05d](https://github.com/AccessKit/accesskit/commit/4aef05d0b34b434c0f0ce2e7583adef3e73bda4d))

## 0.1.0 (2025-03-06)


### Features

* Android adapter ([#500](https://github.com/AccessKit/accesskit/issues/500)) ([7e65ac7](https://github.com/AccessKit/accesskit/commit/7e65ac77d7e108ac5b9f3722f488a2fdf2e3b3e0))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.17.1 to 0.18.0
    * accesskit_consumer bumped from 0.26.0 to 0.27.0
