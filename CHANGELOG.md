# Changelog

## [0.4.42](https://github.com/kindlingai/tessera-stickler/compare/v0.4.41...v0.4.42) (2027-01-01)


### Features

* **lint:** add a reach rule for crates that may not reach another ([#104](https://github.com/kindlingai/tessera-stickler/issues/104)) ([830ceef](https://github.com/kindlingai/tessera-stickler/commit/830ceefb9c8c6eddb597dc9f2ab2ec5d525e16b0))

## [0.4.41](https://github.com/kindlingai/tessera-stickler/compare/v0.4.40...v0.4.41) (2026-12-24)


### Features

* **ci:** add a reusable workflow that falls back when no runner is idle ([#100](https://github.com/kindlingai/tessera-stickler/issues/100)) ([b91b5ea](https://github.com/kindlingai/tessera-stickler/commit/b91b5ea2f2e4d780d6bea5cc608d39e0806db5f3))
* **ci:** run the Mac tests on our own Macs when one is idle ([#102](https://github.com/kindlingai/tessera-stickler/issues/102)) ([17ff592](https://github.com/kindlingai/tessera-stickler/commit/17ff592b6f487d131a8bdc451860446fd7049db7))

## [0.4.40](https://github.com/kindlingai/tessera-stickler/compare/v0.4.39...v0.4.40) (2026-12-23)


### Features

* **style:** add ten copy-voice rules ([#97](https://github.com/kindlingai/tessera-stickler/issues/97)) ([0ed24c1](https://github.com/kindlingai/tessera-stickler/commit/0ed24c1b619abc449f9c3fa5e7c144666eb957d0))

## [0.4.39](https://github.com/kindlingai/tessera-stickler/compare/v0.4.38...v0.4.39) (2026-12-22)


### Features

* **lint:** skip module declarations in copy checks ([#96](https://github.com/kindlingai/tessera-stickler/issues/96)) ([cd169d6](https://github.com/kindlingai/tessera-stickler/commit/cd169d6ccc0c8ebf112e70be566e3bf4bfdfc6b4))


### Bug Fixes

* **lint:** count library testing modules in thin-edge and align placement with layers ([#93](https://github.com/kindlingai/tessera-stickler/issues/93)) ([1c575de](https://github.com/kindlingai/tessera-stickler/commit/1c575de04e9967ca1fe5acd634d3f31418ce9a12))

## [0.4.38](https://github.com/kindlingai/tessera-stickler/compare/v0.4.37...v0.4.38) (2026-12-20)


### Features

* **maps:** support mod_dir_macros and guard lookup cycles ([#90](https://github.com/kindlingai/tessera-stickler/issues/90)) ([8433c52](https://github.com/kindlingai/tessera-stickler/commit/8433c5224f0d9ee3c47827b5ff9a3606c748c95e))

## [0.4.37](https://github.com/kindlingai/tessera-stickler/compare/v0.4.36...v0.4.37) (2026-12-19)


### Features

* **lint:** let a repo list public items another repo uses ([#87](https://github.com/kindlingai/tessera-stickler/issues/87)) ([bd77656](https://github.com/kindlingai/tessera-stickler/commit/bd7765641a34385f782a2e50097fe332a1f95bbe))

## [0.4.36](https://github.com/kindlingai/tessera-stickler/compare/v0.4.35...v0.4.36) (2026-12-19)


### Bug Fixes

* **lint:** count only test-only cfgs as tests, and pair foo/foo_test.rs with foo.rs ([#84](https://github.com/kindlingai/tessera-stickler/issues/84)) ([7152a88](https://github.com/kindlingai/tessera-stickler/commit/7152a8843d77ecb0030919d66ee470b2bf06818a))

## [0.4.35](https://github.com/kindlingai/tessera-stickler/compare/v0.4.34...v0.4.35) (2026-12-19)


### Bug Fixes

* **lint:** let ./ in size limits name the root crate ([#82](https://github.com/kindlingai/tessera-stickler/issues/82)) ([06b4350](https://github.com/kindlingai/tessera-stickler/commit/06b4350f808dc710af3cd374d7ecc91c0b7e7723))

## [0.4.34](https://github.com/kindlingai/tessera-stickler/compare/v0.4.33...v0.4.34) (2026-12-19)


### Bug Fixes

* **gate:** read CI jobs with jq, since gh api --jq takes no --arg ([#80](https://github.com/kindlingai/tessera-stickler/issues/80)) ([bfcbb3a](https://github.com/kindlingai/tessera-stickler/commit/bfcbb3a9de4090050689928423385a9a4c2a8900))

## [0.4.33](https://github.com/kindlingai/tessera-stickler/compare/v0.4.32...v0.4.33) (2026-12-19)


### Features

* **ci:** add shared gate action and reusable checks workflow ([#79](https://github.com/kindlingai/tessera-stickler/issues/79)) ([d7ef217](https://github.com/kindlingai/tessera-stickler/commit/d7ef217c076d4a995a2359707dbf7558529059d9))
* make stickler run on any Rust repo ([#77](https://github.com/kindlingai/tessera-stickler/issues/77)) ([d3a0648](https://github.com/kindlingai/tessera-stickler/commit/d3a0648de6b8763aca778355d1fdd2ec4f92dcb5))

## [0.4.32](https://github.com/kindlingai/tessera-stickler/compare/v0.4.31...v0.4.32) (2026-12-17)


### Features

* **simcheck:** embed with tessera 0.8.6 and K4 weights ([#74](https://github.com/kindlingai/tessera-stickler/issues/74)) ([b153c77](https://github.com/kindlingai/tessera-stickler/commit/b153c773ae947e8a8139750c359f7eebb41ee217))

## [0.4.31](https://github.com/kindlingai/tessera-stickler/compare/v0.4.30...v0.4.31) (2026-12-17)


### Performance

* **lint:** drop per-file AST and token caches after each file ([#72](https://github.com/kindlingai/tessera-stickler/issues/72)) ([ba0cbde](https://github.com/kindlingai/tessera-stickler/commit/ba0cbde843800fff056ec0631a7f6dfe9615c1e9))

## [0.4.30](https://github.com/kindlingai/tessera-stickler/compare/v0.4.29...v0.4.30) (2026-12-17)


### Features

* **action:** keep the simcheck cache in R2 ([#70](https://github.com/kindlingai/tessera-stickler/issues/70)) ([596290c](https://github.com/kindlingai/tessera-stickler/commit/596290c6844d3ea5f1544e281efba9bf7c58ab3f))

## [0.4.29](https://github.com/kindlingai/tessera-stickler/compare/v0.4.28...v0.4.29) (2026-12-16)


### Bug Fixes

* **maps:** follow pub use re-exports of exported macros ([#68](https://github.com/kindlingai/tessera-stickler/issues/68)) ([f8b232b](https://github.com/kindlingai/tessera-stickler/commit/f8b232b83fcd1a11759dd6be04aeffc3006b2a54))

## [0.4.28](https://github.com/kindlingai/tessera-stickler/compare/v0.4.27...v0.4.28) (2026-12-12)


### Bug Fixes

* **action:** pin Node 24 cache and artifact actions in Stickler and CI ([#66](https://github.com/kindlingai/tessera-stickler/issues/66)) ([a67bcc6](https://github.com/kindlingai/tessera-stickler/commit/a67bcc65e8c32ab5c3142ca6d9099836aef395b9))

## [0.4.27](https://github.com/kindlingai/tessera-stickler/compare/v0.4.26...v0.4.27) (2026-12-09)


### Features

* **style:** skip the files that style.skip lists ([#64](https://github.com/kindlingai/tessera-stickler/issues/64)) ([fd6acee](https://github.com/kindlingai/tessera-stickler/commit/fd6acee6433b5b3c594034c589a9b00b206b10c6))

## [0.4.26](https://github.com/kindlingai/tessera-stickler/compare/v0.4.25...v0.4.26) (2026-12-09)


### Bug Fixes

* **simcheck:** keep one copy of the embeddings ([#62](https://github.com/kindlingai/tessera-stickler/issues/62)) ([1a2306f](https://github.com/kindlingai/tessera-stickler/commit/1a2306fa5a97efff5ee68558ad8dd2629d6c8ab4))

## [0.4.25](https://github.com/kindlingai/tessera-stickler/compare/v0.4.24...v0.4.25) (2026-12-06)


### Bug Fixes

* **lint:** fail size breaches in a scoped run only when the change grows them ([#59](https://github.com/kindlingai/tessera-stickler/issues/59)) ([cf9cc6e](https://github.com/kindlingai/tessera-stickler/commit/cf9cc6e871beea2e9c80863a35f0231b4a535073))

## [0.4.24](https://github.com/kindlingai/tessera-stickler/compare/v0.4.23...v0.4.24) (2026-12-05)


### Features

* **lint:** add crate-test-share, a cap on a crate's test code ([#57](https://github.com/kindlingai/tessera-stickler/issues/57)) ([6860ad7](https://github.com/kindlingai/tessera-stickler/commit/6860ad79fc96f62be36f5fd7c340e001f7227a05))

## [0.4.23](https://github.com/kindlingai/tessera-stickler/compare/v0.4.22...v0.4.23) (2026-12-04)


### Features

* **action:** stop pull request simcheck at simcheck_seconds ([#53](https://github.com/kindlingai/tessera-stickler/issues/53)) ([99cfa57](https://github.com/kindlingai/tessera-stickler/commit/99cfa57e57e9e37571b93f1d2ee1c49a472d4a94))

## [0.4.22](https://github.com/kindlingai/tessera-stickler/compare/v0.4.21...v0.4.22) (2026-12-04)


### Features

* **check:** limit simcheck time in stickler run ([#51](https://github.com/kindlingai/tessera-stickler/issues/51)) ([c1fb3ea](https://github.com/kindlingai/tessera-stickler/commit/c1fb3ea55b73765f04947990860a86ae45f9be55))

## [0.4.21](https://github.com/kindlingai/tessera-stickler/compare/v0.4.20...v0.4.21) (2026-12-04)


### Bug Fixes

* **action:** use uniform cache paths and restrict cache writes to main ([#48](https://github.com/kindlingai/tessera-stickler/issues/48)) ([6b2d96d](https://github.com/kindlingai/tessera-stickler/commit/6b2d96d730f19ec772add9954c2d4e4ac1e6dc89))

## [0.4.20](https://github.com/kindlingai/tessera-stickler/compare/v0.4.19...v0.4.20) (2026-12-02)


### Features

* **lint:** limit advice notes to touched files and crates ([#45](https://github.com/kindlingai/tessera-stickler/issues/45)) ([1077656](https://github.com/kindlingai/tessera-stickler/commit/1077656242a01ff035bb1ddf77542f7f3df0a930))

## [0.4.19](https://github.com/kindlingai/tessera-stickler/compare/v0.4.18...v0.4.19) (2026-12-02)


### Bug Fixes

* **action:** pass base SHA on merge_group and push events ([#43](https://github.com/kindlingai/tessera-stickler/issues/43)) ([3955bf0](https://github.com/kindlingai/tessera-stickler/commit/3955bf05644217e18bf1188d6c7466071441cc05))

## [0.4.18](https://github.com/kindlingai/tessera-stickler/compare/v0.4.17...v0.4.18) (2026-12-01)


### Bug Fixes

* **action:** key model caches by revision with stickler-version fallback ([#41](https://github.com/kindlingai/tessera-stickler/issues/41)) ([0c6f6d0](https://github.com/kindlingai/tessera-stickler/commit/0c6f6d08fb0e56d7b8999682cc80cceb10644790))

## [0.4.17](https://github.com/kindlingai/tessera-stickler/compare/v0.4.16...v0.4.17) (2026-12-01)


### Performance

* **lint:** skip unaffected rules for touched diffs and cache Rust parses ([#39](https://github.com/kindlingai/tessera-stickler/issues/39)) ([5831f59](https://github.com/kindlingai/tessera-stickler/commit/5831f59894e598d6a3017c0b62620d85c45c9cc1))

## [0.4.16](https://github.com/kindlingai/tessera-stickler/compare/v0.4.15...v0.4.16) (2026-12-01)


### Features

* **action:** emit GitHub workflow annotations for failing checks ([#36](https://github.com/kindlingai/tessera-stickler/issues/36)) ([56f758b](https://github.com/kindlingai/tessera-stickler/commit/56f758b411930bd9786867db9226110617d2d577))
* **lint:** scope test-share and inline-tests to touched files ([#37](https://github.com/kindlingai/tessera-stickler/issues/37)) ([60fabb7](https://github.com/kindlingai/tessera-stickler/commit/60fabb7d24038ef97aad46361c8b249b7ed115fe))

## [0.4.15](https://github.com/kindlingai/tessera-stickler/compare/v0.4.14...v0.4.15) (2026-12-01)


### Features

* add composite GitHub Action for stickler checks ([#32](https://github.com/kindlingai/tessera-stickler/issues/32)) ([d1427bf](https://github.com/kindlingai/tessera-stickler/commit/d1427bfa59f6e6bc96660e8e127b44c07ffdf157))

## [0.4.14](https://github.com/kindlingai/tessera-stickler/compare/v0.4.13...v0.4.14) (2026-12-01)


### Features

* **lint:** scope size limits to touched files and crates ([#30](https://github.com/kindlingai/tessera-stickler/issues/30)) ([a1f2551](https://github.com/kindlingai/tessera-stickler/commit/a1f2551d49c462ba9623cc4c42a3ab80ff6cd5c4))

## [0.4.13](https://github.com/kindlingai/tessera-stickler/compare/v0.4.12...v0.4.13) (2026-11-30)


### Features

* **lint:** add file_limits, larger file limits for named crates ([#28](https://github.com/kindlingai/tessera-stickler/issues/28)) ([43ec877](https://github.com/kindlingai/tessera-stickler/commit/43ec877556837510631ae7d0c527a98d796671c4))

## [0.4.12](https://github.com/kindlingai/tessera-stickler/compare/v0.4.11...v0.4.12) (2026-11-30)


### Features

* **lint:** skip files that link to another file in the repo ([#26](https://github.com/kindlingai/tessera-stickler/issues/26)) ([d812281](https://github.com/kindlingai/tessera-stickler/commit/d812281513c3a96e35d758eebda9a02f569b19eb))

## [0.4.11](https://github.com/kindlingai/tessera-stickler/compare/v0.4.10...v0.4.11) (2026-11-30)


### Features

* **lint:** add line_limits, larger line limits for named files or crates ([#24](https://github.com/kindlingai/tessera-stickler/issues/24)) ([69c5b02](https://github.com/kindlingai/tessera-stickler/commit/69c5b02c7049d7c9001ef113afc168c991c64a32))

## [0.4.10](https://github.com/kindlingai/tessera-stickler/compare/v0.4.9...v0.4.10) (2026-11-30)


### Features

* **lint:** add kernel_homes, paths that may hold a file type ([#22](https://github.com/kindlingai/tessera-stickler/issues/22)) ([21dfa19](https://github.com/kindlingai/tessera-stickler/commit/21dfa19a1a55f7bbf136fd72591236503f55bab0))

## [0.4.9](https://github.com/kindlingai/tessera-stickler/compare/v0.4.8...v0.4.9) (2026-11-29)


### Bug Fixes

* **maps:** let the maps folder hold a README for people ([#19](https://github.com/kindlingai/tessera-stickler/issues/19)) ([69b6f4a](https://github.com/kindlingai/tessera-stickler/commit/69b6f4ac1e5dad36d626e183696cee866c842890))
* **maps:** split the README comment that lint refused ([#21](https://github.com/kindlingai/tessera-stickler/issues/21)) ([ec6fc28](https://github.com/kindlingai/tessera-stickler/commit/ec6fc28c5278e976b7c5cb2d46bf0eda15d87e74))

## [0.4.8](https://github.com/kindlingai/tessera-stickler/compare/v0.4.7...v0.4.8) (2026-11-29)


### Features

* **maps:** read map verbs and id leads from lint.toml ([#17](https://github.com/kindlingai/tessera-stickler/issues/17)) ([56a27d8](https://github.com/kindlingai/tessera-stickler/commit/56a27d896c20d679d2f182a99e4951be65529c2d))

## [0.4.7](https://github.com/kindlingai/tessera-stickler/compare/v0.4.6...v0.4.7) (2026-11-29)


### Features

* **maps:** check run step env against cli.json and allow profile maps ([#15](https://github.com/kindlingai/tessera-stickler/issues/15)) ([917dfa3](https://github.com/kindlingai/tessera-stickler/commit/917dfa336f85da5ab2970cb49e54c56c0ca7e0e9))

## [0.4.6](https://github.com/kindlingai/tessera-stickler/compare/v0.4.5...v0.4.6) (2026-11-28)


### Performance

* **simcheck:** store embeddings as f16 and screen pairs on a prefix ([#13](https://github.com/kindlingai/tessera-stickler/issues/13)) ([1695c19](https://github.com/kindlingai/tessera-stickler/commit/1695c19ef6574c282d625a9eaf2181bd09ea0e5c))

## [0.4.5](https://github.com/kindlingai/tessera-stickler/compare/v0.4.4...v0.4.5) (2026-11-27)


### Features

* **maps:** check run step args against the package's cli.json ([#11](https://github.com/kindlingai/tessera-stickler/issues/11)) ([68eef9e](https://github.com/kindlingai/tessera-stickler/commit/68eef9e109890594f4647d213edb6b91d3eab162))

## [0.4.4](https://github.com/kindlingai/tessera-stickler/compare/v0.4.3...v0.4.4) (2026-11-26)


### Features

* **lint:** report crate and file sizes against their limits in --json ([#9](https://github.com/kindlingai/tessera-stickler/issues/9)) ([eddbc75](https://github.com/kindlingai/tessera-stickler/commit/eddbc752be1ad730efbd5b20dc0e1d59382ea14c))

## [0.4.3](https://github.com/kindlingai/tessera-stickler/compare/v0.4.2...v0.4.3) (2026-11-24)


### Features

* **maps:** add a context query that prints each step's code ([#7](https://github.com/kindlingai/tessera-stickler/issues/7)) ([f83e1c3](https://github.com/kindlingai/tessera-stickler/commit/f83e1c31e31e033fcd16eae6f586fefbb1d776e0))

## [0.4.2](https://github.com/kindlingai/tessera-stickler/compare/v0.4.1...v0.4.2) (2026-11-24)


### Features

* let spec files hold near-copies of each other ([#6](https://github.com/kindlingai/tessera-stickler/issues/6)) ([0cb1846](https://github.com/kindlingai/tessera-stickler/commit/0cb18463e4c14b7be04ccebd643cd2db55b205c5))


### Bug Fixes

* **ci:** clear the cached tessera checkout before fetching ([ab547ba](https://github.com/kindlingai/tessera-stickler/commit/ab547ba5cc81297c057553b0879f9fa59593fbbb))

## [0.4.1](https://github.com/kindlingai/tessera-stickler/compare/v0.4.0...v0.4.1) (2026-11-24)


### Features

* **maps:** port the task-map checker from tessera ([#4](https://github.com/kindlingai/tessera-stickler/issues/4)) ([0075642](https://github.com/kindlingai/tessera-stickler/commit/00756422bd642a3fde9c7d8834aa45162d4d681b))


### Bug Fixes

* **release:** accept the usage exit code in the smoke check ([c74c684](https://github.com/kindlingai/tessera-stickler/commit/c74c684a4fcdcdac98ba9bccda6813f8c4b3ccd4))

## [0.4.0](https://github.com/kindlingai/tessera-stickler/compare/v0.3.0...v0.4.0) (2026-11-24)


### Features

* stickler, the tessera checks as one program ([2a02b03](https://github.com/kindlingai/tessera-stickler/commit/2a02b039e04d1cbe694e91f6b49a5123ccc1d1c5))


### Bug Fixes

* **style:** drop an unused import in the examples test ([3cf0ea2](https://github.com/kindlingai/tessera-stickler/commit/3cf0ea2490395c94c7a5d46a695310fcdd6e7e7e))
