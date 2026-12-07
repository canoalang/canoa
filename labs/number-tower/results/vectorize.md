
**Rust (`rustc -O`, baseline x86-64: SSE2): packed arithmetic in the machine code of each kernel**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | --- | --- | --- | --- | --- | --- | --- |
| sum | scalar | scalar | paddq x4 | scalar | scalar | scalar | paddd x5 |
| sumBytes | scalar | scalar | scalar | scalar | scalar | scalar | paddd x5 |
| dot | scalar | scalar | pmuludq x6, paddq x8 | scalar | scalar | scalar | pmuludq x4, paddd x5 |
| matmul | scalar | scalar | mulpd x2, addpd x2 | mulpd x2, addpd x2 | scalar | scalar | mulpd x2, addpd x2 |
| sieve | scalar | scalar | scalar | scalar | scalar | scalar | scalar |
| bsearch | scalar | scalar | scalar | scalar | scalar | scalar | scalar |

**Swift (`swiftc -O`, baseline x86-64: SSE2): packed arithmetic in the machine code of each kernel**

| Kernel | A-chk | A-ra | A-none | N64-chk | B-chk | B-ra | C |
| --- | --- | --- | --- | --- | --- | --- | --- |
| sum | scalar | scalar | paddq x4 | scalar | scalar | scalar | paddd x5 |
| sumBytes | scalar | scalar | scalar | scalar | scalar | scalar | paddd x5 |
| dot | scalar | scalar | pmuludq x6, paddq x8 | scalar | scalar | scalar | pmuludq x4, paddd x5 |
| matmul | scalar | scalar | scalar | scalar | scalar | scalar | scalar |
| sieve | scalar | scalar | scalar | scalar | scalar | scalar | scalar |
| bsearch | scalar | scalar | scalar | scalar | scalar | scalar | scalar |
