# L7 hosted ratios

All raw trials and streams are in adjacent JSON files.

| Workload | Host / variant | Time ratio | RSS ratio | Added seconds | Verdict |
| --- | --- | ---: | ---: | ---: | --- |
| ascii | ubuntu-24.04 / bun | 1.055961 | 0.998511 | 0.002393 | unbudgeted |
| bmp | ubuntu-24.04 / bun | 1.492790 | 0.980174 | 0.030362 | unbudgeted |
| pairs | ubuntu-24.04 / bun | 3.031274 | 0.994815 | 0.128215 | unbudgeted |
| invalid-end | ubuntu-24.04 / bun | 3.131468 | 0.994257 | 0.127862 | unbudgeted |
| ascii | ubuntu-24.04 / kotlin | 1.084845 | 1.000510 | 0.008768 | unbudgeted |
| bmp | ubuntu-24.04 / kotlin | 2.201455 | 0.791638 | 0.174602 | unbudgeted |
| pairs | ubuntu-24.04 / kotlin | 2.240538 | 0.734717 | 0.600320 | unbudgeted |
| invalid-end | ubuntu-24.04 / kotlin | 2.535309 | 0.653792 | 0.734412 | unbudgeted |
| ascii | ubuntu-24.04 / node | 1.053448 | 1.004508 | 0.001935 | unbudgeted |
| bmp | ubuntu-24.04 / node | 1.356438 | 0.978871 | 0.014936 | unbudgeted |
| pairs | ubuntu-24.04 / node | 3.223801 | 1.084618 | 0.230323 | unbudgeted |
| invalid-end | ubuntu-24.04 / node | 3.268312 | 1.047031 | 0.235647 | unbudgeted |
| map-cache | ubuntu-24.04 / swift | 0.744510 | 0.999214 | — | pass |
| text-scan | ubuntu-24.04 / swift | 0.453189 | 0.997987 | — | pass |
| ascii-count | ubuntu-24.04 / swift | 0.012706 | 1.002687 | — | unbudgeted |
| map-cache | ubuntu-24.04 / swift-mainactor | 0.769824 | 0.995932 | — | pass |
| text-scan | ubuntu-24.04 / swift-mainactor | 0.460320 | 0.998406 | — | pass |
| ascii-count | ubuntu-24.04 / swift-mainactor | 0.011464 | 1.000407 | — | unbudgeted |
| ascii | xcode-27 / bun | 0.985370 | 0.969269 | -0.000305 | unbudgeted |
| bmp | xcode-27 / bun | 1.509891 | 0.996813 | 0.047890 | unbudgeted |
| pairs | xcode-27 / bun | 4.342010 | 0.872259 | 0.184553 | unbudgeted |
| invalid-end | xcode-27 / bun | 3.468214 | 0.890909 | 0.123017 | unbudgeted |
| ascii | xcode-27 / kotlin | 1.034460 | 1.033809 | 0.001661 | unbudgeted |
| bmp | xcode-27 / kotlin | 3.479635 | 0.771131 | 0.162426 | unbudgeted |
| pairs | xcode-27 / kotlin | 2.782183 | 0.672882 | 0.957474 | unbudgeted |
| invalid-end | xcode-27 / kotlin | 2.847471 | 0.614497 | 1.357284 | unbudgeted |
| ascii | xcode-27 / node | 0.852920 | 1.094065 | -0.001343 | unbudgeted |
| bmp | xcode-27 / node | 2.303349 | 0.977002 | 0.044344 | unbudgeted |
| pairs | xcode-27 / node | 3.168550 | 1.078649 | 0.150428 | unbudgeted |
| invalid-end | xcode-27 / node | 4.084217 | 1.049950 | 0.193988 | unbudgeted |
| map-cache | xcode-27 / swift | 0.768773 | 1.016647 | — | pass |
| text-scan | xcode-27 / swift | 0.511712 | 0.998858 | — | pass |
| ascii-count | xcode-27 / swift | 0.002357 | 0.975278 | — | unbudgeted |
| map-cache | xcode-27 / swift-mainactor | 0.768593 | 1.013033 | — | pass |
| text-scan | xcode-27 / swift-mainactor | 0.551858 | 0.994369 | — | pass |
| ascii-count | xcode-27 / swift-mainactor | 0.003335 | 0.995056 | — | unbudgeted |
