const ticks: (() => void)[] = [];
export function onTick(callback: () => void): void { ticks.push(callback); }
export function runTicks(): void { for (const tick of ticks) tick(); }
