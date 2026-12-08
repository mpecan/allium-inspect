# Changelog

## [0.1.11](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.10...allium-inspect-v0.1.11) (2026-12-08)


### Features

* **app:** publish a spec as a static page with --export, and a page for every PR ([#75](https://github.com/mpecan/allium-inspect/issues/75)) ([8bd527c](https://github.com/mpecan/allium-inspect/commit/8bd527c59a101366785c0e3b7b3dda97b147da73))

## [0.1.10](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.9...allium-inspect-v0.1.10) (2026-12-08)


### Features

* **model:** answer model and plan from allium's library, the binary on request ([#72](https://github.com/mpecan/allium-inspect/issues/72)) ([0ba609c](https://github.com/mpecan/allium-inspect/commit/0ba609c547d5ee67cbc45ca6966b58003a87997a))


### Bug Fixes

* **deps:** update serde_json to 1.0.157 for RUSTSEC-2026-0649 and -0650 ([#73](https://github.com/mpecan/allium-inspect/issues/73)) ([b9ee84f](https://github.com/mpecan/allium-inspect/commit/b9ee84f7f35ef4686822cdcffe7e6c0e15f90c3b))

## [0.1.9](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.8...allium-inspect-v0.1.9) (2026-12-05)


### Features

* **journey:** follow-ups to uses: — miswritten verdict, deeper Stands on, given values, map arrow kinds, CLI diagnostics, words that fit anybody ([#70](https://github.com/mpecan/allium-inspect/issues/70)) ([0d72bab](https://github.com/mpecan/allium-inspect/commit/0d72bab0c9096ecd00a5ac51cf8507922f042831))

## [0.1.8](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.7...allium-inspect-v0.1.8) (2026-12-03)


### Features

* `uses:` — another journey as setup, as often as needed, under new names ([#63](https://github.com/mpecan/allium-inspect/issues/63)) ([a69dfad](https://github.com/mpecan/allium-inspect/commit/a69dfad05720b063aaa2f9407209300a1919720c))
* a map of how journeys join, and the route each step took through the spec ([#62](https://github.com/mpecan/allium-inspect/issues/62)) ([902d6f5](https://github.com/mpecan/allium-inspect/commit/902d6f57d92a7bd074cf4a997db6a0bec6b476c4))
* load an outline up front, with detail, plan obligations and text search on request ([#59](https://github.com/mpecan/allium-inspect/issues/59)) ([a095c19](https://github.com/mpecan/allium-inspect/commit/a095c19682cdff08fc0349156867b66252da9997))
* show allium plan's detail per obligation, and what it owes to constructs not drawn ([#61](https://github.com/mpecan/allium-inspect/issues/61)) ([0188188](https://github.com/mpecan/allium-inspect/commit/018818839149b7d42605808a6ddbc6553334e20f))

## [0.1.7](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.6...allium-inspect-v0.1.7) (2026-12-01)


### Features

* **sim:** calendar months on the calendar, and a stated 30-day convention noted where none anchors them ([#51](https://github.com/mpecan/allium-inspect/issues/51)) ([2ddd7f4](https://github.com/mpecan/allium-inspect/commit/2ddd7f4a79fa38cdb5dcb81ce38e94ef764a82ea))


### Bug Fixes

* **journey:** say how to fix a clause word written under goal: or ends: ([#53](https://github.com/mpecan/allium-inspect/issues/53)) ([23db0ed](https://github.com/mpecan/allium-inspect/commit/23db0ed51b2959d1cead527f3be8398f00c76c2d))
* let receipts survive a squash-merge of a branch main had moved past ([#57](https://github.com/mpecan/allium-inspect/issues/57)) ([3ddece9](https://github.com/mpecan/allium-inspect/commit/3ddece94d411ae0cfb993df36e24f0ed0904c003))
* **sim:** read `?.` across a collection as null for its null members ([#55](https://github.com/mpecan/allium-inspect/issues/55)) ([d157773](https://github.com/mpecan/allium-inspect/commit/d1577732d46bb32570160cbfce80489fc4b79813))


### Code Refactoring

* **model:** one directory walk for specs and journeys, and the watcher follows it ([#52](https://github.com/mpecan/allium-inspect/issues/52)) ([e447e33](https://github.com/mpecan/allium-inspect/commit/e447e33c71da4b9579b7b34c92261af23ff9d305))

## [0.1.6](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.5...allium-inspect-v0.1.6) (2026-11-06)


### Features

* **ui:** keep the page responsive on large spec sets ([#47](https://github.com/mpecan/allium-inspect/issues/47)) ([c3ec916](https://github.com/mpecan/allium-inspect/commit/c3ec91632f21a18825311c4b81bcae9e40a5f864))


### Bug Fixes

* **server:** take tokio 1.53.3 for RUSTSEC-2026-0386 ([#45](https://github.com/mpecan/allium-inspect/issues/45)) ([2801144](https://github.com/mpecan/allium-inspect/commit/28011440f200531592b7bd5ea3c6528e33422cef))
* singular relationships, `?.` on null, calendar durations, recursive search, wrapped goals ([#39](https://github.com/mpecan/allium-inspect/issues/39)–[#43](https://github.com/mpecan/allium-inspect/issues/43)) ([#44](https://github.com/mpecan/allium-inspect/issues/44)) ([d3e015b](https://github.com/mpecan/allium-inspect/commit/d3e015bcd8271fe1095346f985fbb6570cc624d0))

## [0.1.5](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.4...allium-inspect-v0.1.5) (2026-10-20)


### Features

* **journey:** settle an act's context from its provides guard, and iterate `->` projections ([#37](https://github.com/mpecan/allium-inspect/issues/37)) ([e8d049e](https://github.com/mpecan/allium-inspect/commit/e8d049e60daa87324f98557203afaa17c41d81bf))

## [0.1.4](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.3...allium-inspect-v0.1.4) (2026-10-17)


### Bug Fixes

* **journey:** answer a module-qualified call in the module it names ([#32](https://github.com/mpecan/allium-inspect/issues/32)) ([c45775e](https://github.com/mpecan/allium-inspect/commit/c45775eefab6d3bd95c71118cf35dfbe2a2f1cb5))
* **journey:** bind every `creating` line under an act to its own name ([#31](https://github.com/mpecan/allium-inspect/issues/31)) ([c45775e](https://github.com/mpecan/allium-inspect/commit/c45775eefab6d3bd95c71118cf35dfbe2a2f1cb5))
* **sim:** read what a rule removes the same way whichever ensures line comes first ([#33](https://github.com/mpecan/allium-inspect/issues/33)) ([c45775e](https://github.com/mpecan/allium-inspect/commit/c45775eefab6d3bd95c71118cf35dfbe2a2f1cb5))

## [0.1.3](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.2...allium-inspect-v0.1.3) (2026-10-16)


### Features

* **journey:** answer a black box about an instance the act creates with `where` under `creating` ([#18](https://github.com/mpecan/allium-inspect/issues/18)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **journey:** answer a call in `given` or `world` ([#19](https://github.com/mpecan/allium-inspect/issues/19)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **journey:** check a bare word against the states its field declares ([7c262c4](https://github.com/mpecan/allium-inspect/commit/7c262c4af9a53f41fa2b34238311e4fe6915afbc))
* **model:** say before anything runs when a listener can never bind an emission ([7c262c4](https://github.com/mpecan/allium-inspect/commit/7c262c4af9a53f41fa2b34238311e4fe6915afbc))
* **sim:** decide a precondition written inside a rule-level loop ([7c262c4](https://github.com/mpecan/allium-inspect/commit/7c262c4af9a53f41fa2b34238311e4fe6915afbc))


### Bug Fixes

* let the receipt gates survive a squash merge ([7c262c4](https://github.com/mpecan/allium-inspect/commit/7c262c4af9a53f41fa2b34238311e4fe6915afbc))
* **sim:** a temporal trigger on a null deadline is not due ([#20](https://github.com/mpecan/allium-inspect/issues/20)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** apply an emission qualified with another module ([#17](https://github.com/mpecan/allium-inspect/issues/17)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** compute a filtered member's derived fields in its own scope ([#23](https://github.com/mpecan/allium-inspect/issues/23)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** decide an `if` that returns a state word, and keep a comparison with an undecided side undecided ([#21](https://github.com/mpecan/allium-inspect/issues/21)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** evaluate `??` and string `+`, and keep a written value's reason ([#27](https://github.com/mpecan/allium-inspect/issues/27)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** iterate a set literal of state words ([#26](https://github.com/mpecan/allium-inspect/issues/26)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** let a `_` listener parameter take a named argument ([#16](https://github.com/mpecan/allium-inspect/issues/16)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** read a collection pluralised with `es` as its entity ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** seed set-literal config defaults ([#25](https://github.com/mpecan/allium-inspect/issues/25)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** sibling rules read the world as the trigger found it ([#24](https://github.com/mpecan/allium-inspect/issues/24)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **sim:** stop evaluating an instance removed while the clock moves ([#22](https://github.com/mpecan/allium-inspect/issues/22)) ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))
* **ui:** key a journey line's outcomes by their reason too ([eb3b5c4](https://github.com/mpecan/allium-inspect/commit/eb3b5c47076e4347b7580d1170af5f50e5b52a8b))

## [0.1.2](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.1...allium-inspect-v0.1.2) (2026-10-16)


### Bug Fixes

* **journey:** close the eight walk gaps found distilling Forgejo ([#6](https://github.com/mpecan/allium-inspect/issues/6)–[#13](https://github.com/mpecan/allium-inspect/issues/13)) ([#14](https://github.com/mpecan/allium-inspect/issues/14)) ([d76b7af](https://github.com/mpecan/allium-inspect/commit/d76b7af8654b310ccfddc60f2955b9f670bcce4c))

## [0.1.1](https://github.com/mpecan/allium-inspect/compare/allium-inspect-v0.1.0...allium-inspect-v0.1.1) (2026-09-25)


### Bug Fixes

* **journey:** walk what friend-mesh's specs write, and stop a state rule running on another's condition ([13ef520](https://github.com/mpecan/allium-inspect/commit/13ef520a3a9048583902962f3c6860c57dab932f))
* **journey:** walk what friend-mesh's specs write, and stop a state rule running on another's condition ([a7345cf](https://github.com/mpecan/allium-inspect/commit/a7345cfed2a8a96234e880378555f282b515c6e7))
* **model:** the version tests use a stub, not echo and true ([f1c6d54](https://github.com/mpecan/allium-inspect/commit/f1c6d5474538d2e9adccde67274690eddf4c8f20))
* **model:** the version tests use a stub, not echo and true ([2da7fe3](https://github.com/mpecan/allium-inspect/commit/2da7fe3d3ef05aa737f964eb1bacc635d7a5bb80))
* **sim:** a state rule finds its instance whatever name the firing carries it under ([690397c](https://github.com/mpecan/allium-inspect/commit/690397c975f58fbfe57dae83153bba3b7e8d5ee9))
* **ui:** a word the spec declares as a state is sent as one, and a removal is shown ([75cf3bd](https://github.com/mpecan/allium-inspect/commit/75cf3bd12c58339f94fe3ec6a3f860b04591bb02))
