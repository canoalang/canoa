# L8 hosted per-kernel results

Time and RSS ratios divide candidate by reference. No aggregate score or formal fixed-host gate is adopted.

| Host / profile | Kernel | Proved / native time | Proved / native RSS | Checked / native time | Proved / wrapping32 time | Proved / wrapping32 RSS | Start | Native comparison |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| ubuntu-24.04 / bun | sum | 1.006008 | 1.049756 | 1.003438 | 1.387731 | 1.048818 | 2.0 | fits both |
| ubuntu-24.04 / bun | sumBytes | 1.035301 | 1.053381 | 0.990980 | 1.239026 | 1.059937 | 2.0 | fits both |
| ubuntu-24.04 / bun | dot | 2.502800 | 1.045996 | 2.688913 | 3.966879 | 1.047470 | 2.0 | miss |
| ubuntu-24.04 / bun | fib | 0.981614 | 1.066648 | 1.884481 | 0.983687 | 1.065093 | 2.0 | fits both |
| ubuntu-24.04 / bun | sieve | 1.259338 | 1.031825 | 1.271177 | 1.243788 | 1.027795 | 2.0 | fits both |
| ubuntu-24.04 / bun | format | 1.264761 | 1.280011 | 1.279776 | 1.269914 | 1.283300 | 2.0 | fits both |
| ubuntu-24.04 / bun | bsearch | 0.694964 | 1.043088 | 1.014258 | 0.995173 | 1.048348 | 2.0 | fits both |
| ubuntu-24.04 / bun | matmul | 1.002839 | 1.051319 | 1.353910 | 1.013476 | 1.050820 | 2.0 | fits both |
| ubuntu-24.04 / kotlin | sum | 1.339275 | 1.108352 | 1.324648 | 1.327602 | 1.106576 | 2.2 | fits both |
| ubuntu-24.04 / kotlin | sumBytes | 1.031499 | 1.028443 | 1.354654 | 0.991875 | 1.028535 | 2.2 | fits both |
| ubuntu-24.04 / kotlin | dot | 2.762956 | 1.172167 | 4.502055 | 2.628545 | 1.172527 | 2.2 | miss |
| ubuntu-24.04 / kotlin | fib | 0.952123 | 1.032481 | 1.463105 | 1.050406 | 1.034793 | 2.2 | fits both |
| ubuntu-24.04 / kotlin | sieve | 1.349586 | 1.031159 | 1.435106 | 1.326584 | 1.030557 | 2.2 | fits both |
| ubuntu-24.04 / kotlin | format | 0.979409 | 1.032279 | 1.168576 | 1.145204 | 1.031094 | 2.2 | fits both |
| ubuntu-24.04 / kotlin | bsearch | 1.179267 | 1.121658 | 1.258542 | 1.213227 | 1.123490 | 2.2 | fits both |
| ubuntu-24.04 / kotlin | matmul | 3.194406 | 1.034003 | 3.807490 | 3.361071 | 1.033764 | 4.0 | fits both |
| ubuntu-24.04 / node | sum | 1.623339 | 1.012302 | 1.560995 | 2.102835 | 1.013246 | 2.0 | fits both |
| ubuntu-24.04 / node | sumBytes | 0.992251 | 1.021959 | 2.509765 | 1.215662 | 1.013132 | 2.0 | fits both |
| ubuntu-24.04 / node | dot | 2.923879 | 1.005679 | 3.053100 | 3.041161 | 1.016377 | 2.0 | miss |
| ubuntu-24.04 / node | fib | 1.023025 | 1.021180 | 0.983026 | 1.030083 | 1.017545 | 2.0 | fits both |
| ubuntu-24.04 / node | sieve | 1.193935 | 1.009587 | 1.265394 | 1.171711 | 1.011130 | 2.0 | fits both |
| ubuntu-24.04 / node | format | 2.163952 | 1.248963 | 2.034804 | 2.034610 | 1.244911 | 2.0 | miss |
| ubuntu-24.04 / node | bsearch | 0.623135 | 1.012984 | 1.021349 | 0.980140 | 1.010670 | 2.0 | fits both |
| ubuntu-24.04 / node | matmul | 0.969661 | 1.012362 | 1.925773 | 0.999222 | 1.013297 | 2.0 | fits both |
| ubuntu-24.04 / rust | sum | 2.810561 | 1.698100 | 2.823223 | 2.821928 | 1.706921 | 2.0 | miss |
| ubuntu-24.04 / rust | sumBytes | 1.855819 | 1.019118 | 4.333743 | 1.852763 | 1.006598 | 2.0 | fits both |
| ubuntu-24.04 / rust | dot | 2.312405 | 1.805423 | 2.516252 | 2.486624 | 1.808290 | 2.0 | miss |
| ubuntu-24.04 / rust | fib | 1.536774 | 1.010020 | 1.576761 | 1.539206 | 0.985015 | 2.0 | fits both |
| ubuntu-24.04 / rust | sieve | 0.956079 | 1.001160 | 1.269062 | 0.958777 | 0.994528 | 2.0 | fits both |
| ubuntu-24.04 / rust | format | 1.053513 | 0.990975 | 1.050745 | 1.056071 | 1.015729 | 2.0 | fits both |
| ubuntu-24.04 / rust | bsearch | 1.697322 | 1.734409 | 1.725963 | 1.740156 | 1.731353 | 2.0 | fits both |
| ubuntu-24.04 / rust | matmul | 1.146811 | 1.024808 | 3.836235 | 1.008262 | 0.994043 | 2.0 | fits both |
| ubuntu-24.04 / swift | sum | 1.755496 | 1.000122 | 1.756828 | 3.576150 | 1.302042 | 2.0 | fits both |
| ubuntu-24.04 / swift | sumBytes | 0.999870 | 1.002082 | 3.038919 | 1.851396 | 1.001456 | 2.0 | fits both |
| ubuntu-24.04 / swift | dot | 1.708568 | 1.000000 | 1.706730 | 3.708342 | 1.460715 | 2.0 | fits both |
| ubuntu-24.04 / swift | fib | 1.649376 | 0.997914 | 1.792847 | 1.222144 | 1.000418 | 2.0 | fits both |
| ubuntu-24.04 / swift | sieve | 1.042216 | 1.002916 | 1.174024 | 0.996496 | 1.004166 | 2.0 | fits both |
| ubuntu-24.04 / swift | format | 1.417697 | 1.078869 | 1.416706 | 1.427008 | 1.074965 | 2.0 | fits both |
| ubuntu-24.04 / swift | bsearch | 1.154252 | 0.999556 | 1.774805 | 1.319448 | 1.342780 | 2.0 | fits both |
| ubuntu-24.04 / swift | matmul | 1.331624 | 0.997983 | 1.763285 | 1.340197 | 0.991318 | 2.0 | fits both |
| ubuntu-24.04 / swift-mainactor | sum | 1.447492 | 1.002524 | 1.329538 | 2.687240 | 1.301582 | 2.0 | fits both |
| ubuntu-24.04 / swift-mainactor | sumBytes | 1.002156 | 1.004916 | 3.165638 | 1.859084 | 0.999389 | 2.0 | fits both |
| ubuntu-24.04 / swift-mainactor | dot | 2.011211 | 1.002540 | 2.013959 | 4.104877 | 1.466507 | 2.0 | miss |
| ubuntu-24.04 / swift-mainactor | fib | 1.931673 | 0.997715 | 1.848501 | 1.443730 | 0.996671 | 2.0 | fits both |
| ubuntu-24.04 / swift-mainactor | sieve | 0.962086 | 1.004306 | 1.238174 | 0.971229 | 1.004590 | 2.0 | fits both |
| ubuntu-24.04 / swift-mainactor | format | 1.486819 | 1.078707 | 1.480523 | 1.467745 | 1.076883 | 2.0 | fits both |
| ubuntu-24.04 / swift-mainactor | bsearch | 1.737185 | 1.001975 | 1.800335 | 2.013232 | 1.336125 | 2.0 | fits both |
| ubuntu-24.04 / swift-mainactor | matmul | 1.259400 | 0.997819 | 1.695979 | 1.254449 | 1.000198 | 2.0 | fits both |
| xcode-27 / swift | sum | 3.782661 | 1.006325 | 3.823634 | 8.294788 | 1.387739 | 2.0 | miss |
| xcode-27 / swift | sumBytes | 1.021627 | 1.006742 | 7.103640 | 3.742869 | 1.011161 | 2.0 | fits both |
| xcode-27 / swift | dot | 2.956753 | 1.005155 | 3.159423 | 8.214425 | 1.553022 | 2.0 | miss |
| xcode-27 / swift | fib | 1.250245 | 0.993515 | 1.269330 | 1.336147 | 0.997396 | 2.0 | fits both |
| xcode-27 / swift | sieve | 0.813877 | 1.218999 | 1.209561 | 0.890505 | 0.702716 | 2.0 | fits both |
| xcode-27 / swift | format | 2.961516 | 1.134300 | 3.011467 | 2.756055 | 1.157679 | 2.0 | miss |
| xcode-27 / swift | bsearch | 1.378933 | 0.996918 | 1.638250 | 1.988122 | 1.428781 | 2.0 | fits both |
| xcode-27 / swift | matmul | 1.266371 | 1.017758 | 1.717339 | 1.342153 | 1.014412 | 2.0 | fits both |
| xcode-27 / swift-mainactor | sum | 4.909059 | 0.998867 | 2.248666 | 5.946789 | 1.380579 | 2.0 | miss |
| xcode-27 / swift-mainactor | sumBytes | 1.210520 | 1.007821 | 17.370362 | 4.967616 | 1.006645 | 2.0 | fits both |
| xcode-27 / swift-mainactor | dot | 3.843885 | 1.001828 | 3.437287 | 6.977286 | 1.545403 | 2.0 | miss |
| xcode-27 / swift-mainactor | fib | 1.192737 | 1.019711 | 1.236752 | 1.278494 | 1.002614 | 2.0 | fits both |
| xcode-27 / swift-mainactor | sieve | 0.787482 | 1.000000 | 1.481822 | 0.761372 | 1.182196 | 2.0 | fits both |
| xcode-27 / swift-mainactor | format | 2.525851 | 1.140635 | 2.648780 | 2.922719 | 1.353912 | 2.0 | miss |
| xcode-27 / swift-mainactor | bsearch | 1.149997 | 1.001023 | 1.139427 | 1.455123 | 1.427948 | 2.0 | fits both |
| xcode-27 / swift-mainactor | matmul | 1.211200 | 1.022002 | 1.602645 | 1.235644 | 0.997807 | 2.0 | fits both |
