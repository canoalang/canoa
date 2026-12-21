package conformance

private val ticks = mutableListOf<() -> Unit>()
fun onTick(callback: () -> Unit) { ticks.add(callback) }
fun runTicks() { for (tick in ticks) tick() }
