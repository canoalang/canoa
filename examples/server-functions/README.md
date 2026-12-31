# Server functions

A `server fn` lives on one backend (proposal [B-06](../../spec/proposals/B-06-server-functions.md)). It is declared
like any function and called like any function. Canoa keeps its body in the program of its backend, and puts a call of
the transport module in the place of a call in every other program.

`canoa.json` names two backends and one target:

| Program | Command | Target | Holds the body of |
| --- | --- | --- | --- |
| the client | `canoa run` | `ts` | nothing |
| the backend `api` | `canoa run --backend api` | `rust` | `total`, `buy`, `main.receipt` |
| the backend `billing` | `canoa run --backend billing` | `ts` | `charge` |

The transport is [`src/bus.cn`](src/bus.cn), a module of this project that has no network: it prints what Canoa asks
of it. A real transport, such as `remo/rpc` of Remo, makes an HTTP route in `expose` and sends a request in `invoke`.

`total`, `buy` and `charge` stand at the top of a module. `receipt` stands in `main` of [`src/api.cn`](src/api.cn), as
the value of a `const`: `server async (order: int): string => ...`. Its address is `main.receipt`. It uses the constant
`prefix` of `main`, which goes with the body.

```
$ canoa run --backend api
expose  api  shop/orders  total
expose  api  shop/orders  buy
expose  api  shop/api  main.receipt
api runs in the backend api
local   api  shop/orders  total
total 1 signed with s3cret-key
33
local   api  shop/api  main.receipt
receipt-7

$ canoa run
client-title: the client runs in another program
canoa: trap: invoke  api  shop/orders  total  at (this server): this transport has no network
```

## What each program holds

A server function uses the variables, the functions and the imports around it. The programs share the source and never
the memory, and each one holds only what it uses. Look for these after `canoa build`, `canoa build --backend api` and
`canoa build --backend billing`:

| In the source | `out/client` | `out/api` | `out/billing` |
| --- | --- | --- | --- |
| `s3cret-key`, exported by [`src/keys.cn`](src/keys.cn) | no | yes | no |
| `calls`, a `let` that only `total` uses | no | yes | no |
| `client-title`, a constant of [`src/main.cn`](src/main.cn) | yes | no | no |

When `main` of the client reads `calls` too, every build stops: each program has its own copy, so the client would never
see the count of the backend. Pass the value as a parameter or as a result.
