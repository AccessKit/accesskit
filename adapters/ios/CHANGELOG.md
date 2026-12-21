# Changelog

## [0.4.0](https://github.com/AccessKit/accesskit/compare/accesskit_ios-v0.3.0...accesskit_ios-v0.4.0) (2026-12-21)


### Features

* Expose text attributes on mobile ([#894](https://github.com/AccessKit/accesskit/issues/894)) ([f01bd07](https://github.com/AccessKit/accesskit/commit/f01bd07c9155eb85a1f2191af244ef32a2f5ffb4))


### Bug Fixes

* Expose Toggled::Mixed state on macOS and iOS ([#899](https://github.com/AccessKit/accesskit/issues/899)) ([82f3f8e](https://github.com/AccessKit/accesskit/commit/82f3f8ea114561f640ca0119d4381fcf197945f4))
* Hit-test in the view's coordinate space on iOS ([#921](https://github.com/AccessKit/accesskit/issues/921)) ([a46609f](https://github.com/AccessKit/accesskit/commit/a46609f27fc52d22a6c109f189b89734af64198b))
* Update minimum supported Rust version to 1.89 ([#914](https://github.com/AccessKit/accesskit/issues/914)) ([f476f6b](https://github.com/AccessKit/accesskit/commit/f476f6b1c1856950c6f9b80a00f7d197dca47c1e))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.39.3 to 0.40.0

## [0.3.0](https://github.com/AccessKit/accesskit/compare/accesskit_ios-v0.2.2...accesskit_ios-v0.3.0) (2026-12-06)


### Features

* Support text inputs on iOS ([#884](https://github.com/AccessKit/accesskit/issues/884)) ([abb8c35](https://github.com/AccessKit/accesskit/commit/abb8c35a38063f5f2f5e29218932ad10c8220eaf))


### Bug Fixes

* Expose children of focusable iOS containers to VoiceOver ([#873](https://github.com/AccessKit/accesskit/issues/873)) ([15e7bbc](https://github.com/AccessKit/accesskit/commit/15e7bbcbac41be459c1791b95c838c071e5a2ecb))
* Only hit-test iOS accessibility elements ([#862](https://github.com/AccessKit/accesskit/issues/862)) ([432d066](https://github.com/AccessKit/accesskit/commit/432d06659e0a6708fb206e266d65752dd372deeb))
* Use public accessibilityHitTest:withEvent: on iOS ([#888](https://github.com/AccessKit/accesskit/issues/888)) ([26b3a84](https://github.com/AccessKit/accesskit/commit/26b3a84daa071fb17081a7635479a75427f2c1eb))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.39.2 to 0.39.3

## [0.2.2](https://github.com/AccessKit/accesskit/compare/accesskit_ios-v0.2.1...accesskit_ios-v0.2.2) (2026-10-25)


### Bug Fixes

* Don't move focus when VoiceOver moves to an element on iOS ([#815](https://github.com/AccessKit/accesskit/issues/815)) ([466e24e](https://github.com/AccessKit/accesskit/commit/466e24e252103f4d82bd6fbab98141b551e46e0c))
* Fully drop iOS SubclassingAdapter if KVO is detected ([#839](https://github.com/AccessKit/accesskit/issues/839)) ([9671c2d](https://github.com/AccessKit/accesskit/commit/9671c2d3122c091b9e6c4f0e33021e3dce1377b1))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.25.1 to 0.25.2
    * accesskit_consumer bumped from 0.39.1 to 0.39.2

## [0.2.1](https://github.com/AccessKit/accesskit/compare/accesskit_ios-v0.2.0...accesskit_ios-v0.2.1) (2026-09-25)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.25.0 to 0.25.1
    * accesskit_consumer bumped from 0.39.0 to 0.39.1

## [0.2.0](https://github.com/AccessKit/accesskit/compare/accesskit_ios-v0.1.2...accesskit_ios-v0.2.0) (2026-08-29)


### Features

* Add html_id node property ([#776](https://github.com/AccessKit/accesskit/issues/776)) ([5332ac0](https://github.com/AccessKit/accesskit/commit/5332ac0927b7fb78eff6b8b68c21ef4c801aae7c))


### Bug Fixes

* Support live updates for non-label nodes on macOS and iOS ([#782](https://github.com/AccessKit/accesskit/issues/782)) ([e6ae72f](https://github.com/AccessKit/accesskit/commit/e6ae72f38ba06f082fac951726cf330c52566c83))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.24.1 to 0.25.0
    * accesskit_consumer bumped from 0.38.0 to 0.39.0

## [0.1.2](https://github.com/AccessKit/accesskit/compare/accesskit_ios-v0.1.1...accesskit_ios-v0.1.2) (2026-07-14)


### Bug Fixes

* Support iOS 15+ ([#729](https://github.com/AccessKit/accesskit/issues/729)) ([a2af5ec](https://github.com/AccessKit/accesskit/commit/a2af5ecb89102bfc055a3db368eb011b8708c435))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.37.0 to 0.38.0

## [0.1.1](https://github.com/AccessKit/accesskit/compare/accesskit_ios-v0.1.0...accesskit_ios-v0.1.1) (2026-06-12)


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit bumped from 0.24.0 to 0.24.1
    * accesskit_consumer bumped from 0.36.0 to 0.37.0

## 0.1.0 (2026-05-11)


### Features

* Basic iOS adapter ([#710](https://github.com/AccessKit/accesskit/issues/710)) ([2dbb06f](https://github.com/AccessKit/accesskit/commit/2dbb06fb3dcc5369cb10fb901490ddf34017f56a))


### Dependencies

* The following workspace dependencies were updated
  * dependencies
    * accesskit_consumer bumped from 0.35.0 to 0.36.0
