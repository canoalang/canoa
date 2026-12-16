# L6 hosted ratios

Raw trial data and streams are retained in the adjacent JSON files.

| Workload | Host / variant | Candidate aliases | Time | Peak RSS | Budget result |
| --- | --- | --- | ---: | ---: | --- |
| reducer | ubuntu-24.04 / bun | every, some, two, take | 0.9948 | 0.9966 | pass |
| machine | ubuntu-24.04 / bun | every | 2.8010 | 1.2069 | fail |
| machine | ubuntu-24.04 / bun | some, two, take | 0.9962 | 0.9929 | pass |
| tree | ubuntu-24.04 / bun | every | 0.9999 | 1.0081 | pass |
| tree | ubuntu-24.04 / bun | some, take | 10.3541 | 1.0979 | fail |
| tree | ubuntu-24.04 / bun | two | 1.0053 | 0.8895 | pass |
| chain | ubuntu-24.04 / bun | every | 1.0683 | 1.0060 | pass |
| chain | ubuntu-24.04 / bun | some, take | 692.4821 | 31.2597 | fail |
| chain | ubuntu-24.04 / bun | two | 1.0322 | 1.0100 | pass |
| reducer-history | ubuntu-24.04 / bun | every, some, two, take | 4.5158 | 2.9703 | unbudgeted |
| reducer | ubuntu-24.04 / kotlin | every, some, two, take | 1.0270 | 1.0030 | pass |
| machine | ubuntu-24.04 / kotlin | every | 2.9438 | 2.2738 | fail |
| machine | ubuntu-24.04 / kotlin | some, two, take | 1.0699 | 1.0015 | pass |
| tree | ubuntu-24.04 / kotlin | every | 1.0029 | 1.0009 | pass |
| tree | ubuntu-24.04 / kotlin | some, take | 5.9816 | 2.7576 | fail |
| tree | ubuntu-24.04 / kotlin | two | 0.9939 | 0.9995 | pass |
| chain | ubuntu-24.04 / kotlin | every | 0.9347 | 1.0005 | pass |
| chain | ubuntu-24.04 / kotlin | some, take | 254.2455 | 47.5426 | fail |
| chain | ubuntu-24.04 / kotlin | two | 0.9283 | 0.9996 | pass |
| reducer-history | ubuntu-24.04 / kotlin | every, some, two, take | 4.5639 | 6.6887 | unbudgeted |
| reducer | ubuntu-24.04 / node | every, some, two, take | 1.0133 | 0.9989 | pass |
| machine | ubuntu-24.04 / node | every | 1.8486 | 1.4725 | fail |
| machine | ubuntu-24.04 / node | some, two, take | 1.0074 | 1.0059 | pass |
| tree | ubuntu-24.04 / node | every | 0.9969 | 1.0010 | pass |
| tree | ubuntu-24.04 / node | some, take | 9.3517 | 1.2039 | fail |
| tree | ubuntu-24.04 / node | two | 0.9900 | 1.0507 | pass |
| chain | ubuntu-24.04 / node | every | 0.8933 | 1.0254 | pass |
| chain | ubuntu-24.04 / node | some, take | 352.9864 | 22.9511 | fail |
| chain | ubuntu-24.04 / node | two | 0.7850 | 0.9771 | pass |
| reducer-history | ubuntu-24.04 / node | every, some, two, take | 6.7887 | 1.9278 | unbudgeted |
| reducer | ubuntu-24.04 / rust | every, some, two, take | 0.9990 | 0.9971 | pass |
| machine | ubuntu-24.04 / rust | every | 62.5656 | 1.3958 | fail |
| machine | ubuntu-24.04 / rust | some, two, take | 1.0005 | 0.9917 | pass |
| tree | ubuntu-24.04 / rust | every | 1.0030 | 0.9980 | pass |
| tree | ubuntu-24.04 / rust | some, take | 10.7045 | 1.5579 | fail |
| tree | ubuntu-24.04 / rust | two | 1.6103 | 0.9980 | fail |
| chain | ubuntu-24.04 / rust | every | 0.9840 | 0.9947 | pass |
| chain | ubuntu-24.04 / rust | some, take | 3382.0591 | 93.3298 | fail |
| chain | ubuntu-24.04 / rust | two | 1.0224 | 1.0018 | pass |
| reducer-history | ubuntu-24.04 / rust | every, some, two, take | 0.9964 | 1.0002 | unbudgeted |
| reducer | ubuntu-24.04 / swift | every, some, two, take | 1.0006 | 0.9966 | pass |
| machine | ubuntu-24.04 / swift | every | 3.9867 | 1.0498 | fail |
| machine | ubuntu-24.04 / swift | some, two, take | 1.0004 | 1.0064 | pass |
| tree | ubuntu-24.04 / swift | every | 0.9968 | 0.9999 | pass |
| tree | ubuntu-24.04 / swift | some, take | 1.1179 | 0.9980 | pass |
| tree | ubuntu-24.04 / swift | two | 0.9988 | 1.0010 | pass |
| chain | ubuntu-24.04 / swift | every | 1.0144 | 0.9994 | pass |
| chain | ubuntu-24.04 / swift | some, take | 1.2349 | 1.0039 | pass |
| chain | ubuntu-24.04 / swift | two | 0.9927 | 1.0004 | pass |
| reducer-history | ubuntu-24.04 / swift | every, some, two, take | 1.0008 | 1.0013 | unbudgeted |
| reducer | ubuntu-24.04 / swift-mainactor | every, some, two, take | 1.0009 | 1.0016 | pass |
| machine | ubuntu-24.04 / swift-mainactor | every | 3.7567 | 1.0441 | fail |
| machine | ubuntu-24.04 / swift-mainactor | some, two, take | 1.0082 | 0.9950 | pass |
| tree | ubuntu-24.04 / swift-mainactor | every | 0.8948 | 1.0005 | pass |
| tree | ubuntu-24.04 / swift-mainactor | some, take | 1.1145 | 1.0019 | pass |
| tree | ubuntu-24.04 / swift-mainactor | two | 0.9977 | 0.9984 | pass |
| chain | ubuntu-24.04 / swift-mainactor | every | 0.9934 | 0.9892 | pass |
| chain | ubuntu-24.04 / swift-mainactor | some, take | 1.1803 | 0.9922 | pass |
| chain | ubuntu-24.04 / swift-mainactor | two | 0.9998 | 0.9953 | pass |
| reducer-history | ubuntu-24.04 / swift-mainactor | every, some, two, take | 0.9992 | 1.0000 | unbudgeted |
| reducer | xcode-27 / bun | every, some, two, take | 0.9901 | 1.0056 | pass |
| machine | xcode-27 / bun | every | 2.3451 | 1.5435 | fail |
| machine | xcode-27 / bun | some, two, take | 0.8626 | 1.0048 | pass |
| tree | xcode-27 / bun | every | 0.9992 | 1.1148 | pass |
| tree | xcode-27 / bun | some, take | 9.8599 | 1.1736 | fail |
| tree | xcode-27 / bun | two | 1.0365 | 1.0301 | pass |
| chain | xcode-27 / bun | every | 0.8751 | 1.0015 | pass |
| chain | xcode-27 / bun | some, take | 454.4238 | 31.3402 | fail |
| chain | xcode-27 / bun | two | 1.3646 | 1.0026 | pass |
| reducer-history | xcode-27 / bun | every, some, two, take | 4.4899 | 3.5605 | unbudgeted |
| reducer | xcode-27 / kotlin | every, some, two, take | 0.9074 | 0.9760 | pass |
| machine | xcode-27 / kotlin | every | 2.3356 | 3.8487 | fail |
| machine | xcode-27 / kotlin | some, two, take | 1.0973 | 1.0004 | pass |
| tree | xcode-27 / kotlin | every | 1.0505 | 1.0038 | pass |
| tree | xcode-27 / kotlin | some, take | 5.5508 | 1.7743 | fail |
| tree | xcode-27 / kotlin | two | 0.7548 | 0.9087 | pass |
| chain | xcode-27 / kotlin | every | 0.8941 | 1.0107 | pass |
| chain | xcode-27 / kotlin | some, take | 273.0152 | 26.2201 | fail |
| chain | xcode-27 / kotlin | two | 1.0152 | 1.0009 | pass |
| reducer-history | xcode-27 / kotlin | every, some, two, take | 4.6714 | 5.6230 | unbudgeted |
| reducer | xcode-27 / node | every, some, two, take | 0.9181 | 1.0001 | pass |
| machine | xcode-27 / node | every | 1.4849 | 1.4680 | pass |
| machine | xcode-27 / node | some, two, take | 0.9514 | 0.9988 | pass |
| tree | xcode-27 / node | every | 0.9597 | 1.0152 | pass |
| tree | xcode-27 / node | some, take | 9.3551 | 1.1666 | fail |
| tree | xcode-27 / node | two | 0.9732 | 0.9981 | pass |
| chain | xcode-27 / node | every | 0.6921 | 0.9710 | pass |
| chain | xcode-27 / node | some, take | 433.5319 | 15.9830 | fail |
| chain | xcode-27 / node | two | 1.0182 | 0.9822 | pass |
| reducer-history | xcode-27 / node | every, some, two, take | 6.8228 | 2.1506 | unbudgeted |
| reducer | xcode-27 / rust | every, some, two, take | 1.0859 | 1.0025 | pass |
| machine | xcode-27 / rust | every | 46.8063 | 1.3414 | fail |
| machine | xcode-27 / rust | some, two, take | 0.9218 | 1.0000 | pass |
| tree | xcode-27 / rust | every | 0.9382 | 1.0020 | pass |
| tree | xcode-27 / rust | some, take | 11.1630 | 1.5191 | fail |
| tree | xcode-27 / rust | two | 0.9956 | 0.9980 | pass |
| chain | xcode-27 / rust | every | 1.2009 | 1.0000 | pass |
| chain | xcode-27 / rust | some, take | 1157.7641 | 74.7417 | fail |
| chain | xcode-27 / rust | two | 0.6553 | 1.0000 | pass |
| reducer-history | xcode-27 / rust | every, some, two, take | 1.0307 | 1.0001 | unbudgeted |
| reducer | xcode-27 / swift | every, some, two, take | 1.0107 | 1.0074 | pass |
| machine | xcode-27 / swift | every | 1.5861 | 1.0030 | fail |
| machine | xcode-27 / swift | some, two, take | 1.0365 | 0.9980 | pass |
| tree | xcode-27 / swift | every | 0.9617 | 0.9402 | pass |
| tree | xcode-27 / swift | some, take | 1.1218 | 1.0058 | pass |
| tree | xcode-27 / swift | two | 0.9452 | 0.9976 | pass |
| chain | xcode-27 / swift | every | 0.9039 | 0.9988 | pass |
| chain | xcode-27 / swift | some, take | 1.0414 | 0.9977 | pass |
| chain | xcode-27 / swift | two | 0.9976 | 1.0000 | pass |
| reducer-history | xcode-27 / swift | every, some, two, take | 0.9988 | 1.0010 | unbudgeted |
| reducer | xcode-27 / swift-mainactor | every, some, two, take | 0.9762 | 0.9918 | pass |
| machine | xcode-27 / swift-mainactor | every | 1.6831 | 0.9931 | fail |
| machine | xcode-27 / swift-mainactor | some, two, take | 0.9705 | 0.9970 | pass |
| tree | xcode-27 / swift-mainactor | every | 0.9437 | 1.0225 | pass |
| tree | xcode-27 / swift-mainactor | some, take | 1.1163 | 1.0061 | pass |
| tree | xcode-27 / swift-mainactor | two | 0.9480 | 1.0399 | pass |
| chain | xcode-27 / swift-mainactor | every | 1.1575 | 0.9965 | pass |
| chain | xcode-27 / swift-mainactor | some, take | 0.9980 | 0.9976 | pass |
| chain | xcode-27 / swift-mainactor | two | 1.0672 | 0.9919 | pass |
| reducer-history | xcode-27 / swift-mainactor | every, some, two, take | 0.9852 | 0.9997 | unbudgeted |

This table does not adopt a language rule or establish the fixed-host regression baseline.
