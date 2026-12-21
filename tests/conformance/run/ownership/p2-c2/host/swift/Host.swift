@MainActor private var ticks: [@MainActor () -> Void] = []
@MainActor func onTick(_ callback: @escaping @MainActor () -> Void) { ticks.append(callback) }
@MainActor func runTicks() { for tick in ticks { tick() } }
