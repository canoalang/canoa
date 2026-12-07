// C16. A view of top-level state that lives across an `await` (ASY2: other tasks run there).
// Canoa: let sessions: Map<string, Session> = Map()
//        async fn handle(id: string): string { const s = sessions.get(id)!; await pause(); return s.user }
//        async fn rename(id: string) { sessions.get(id)!.user = "changed" }   // runs at the await
// `const s` has its own value (VAL1): expected "ana". With an alias this code prints "changed".
type Session = { user: string }
let sessions = new Map<string, Session>()
function pause(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0))
}
async function handle(id: string): Promise<string> {
  const s = sessions.get(id) as Session // ALIAS: no statement of this function changes `sessions`
  await pause()
  return s.user
}
async function rename(id: string): Promise<void> {
  ;(sessions.get(id) as Session).user = "changed"
}
sessions.set("1", { user: "ana" })
const task = handle("1")
await rename("1")
console.log(`C16 expected "ana", got "${await task}"`)
