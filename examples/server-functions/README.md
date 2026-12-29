# Server functions

A `server fn` lives on one backend (proposal [B-06](../../spec/proposals/B-06-server-functions.md)). It is declared
like any function and called like any function. Canoa keeps its body in the program of its backend, and puts a call of
the transport module in the place of a call in every other program.

`canoa.json` names two backends and one target:

| Program | Command | Target | Holds the body of |
| --- | --- | --- | --- |
| the client | `canoa run` | `ts` | nothing |
| the backend `api` | `canoa run --backend api` | `rust` | `total`, `buy` |
| the backend `billing` | `canoa run --backend billing` | `ts` | `charge` |

The transport is [`src/bus.cn`](src/bus.cn), a module of this project that has no network: it prints what Canoa asks
of it. A real transport, such as `remo/rpc` of Remo, makes an HTTP route in `expose` and sends a request in `invoke`.

```
$ canoa run --backend api
expose  api  shop/orders  total
expose  api  shop/orders  buy
api runs in the backend api
local   api  shop/orders  total
total signed with s3cret-key
33

$ canoa run
the client runs in another program
canoa: trap: invoke  api  shop/orders  total  at (this server): this transport has no network
```

After `canoa build`, `canoa build --backend api` and `canoa build --backend billing`, the text `s3cret-key` is in
`out/api` only: the constant `secret` and the function `tax` are used by the bodies alone, so they leave the other
programs with them.
