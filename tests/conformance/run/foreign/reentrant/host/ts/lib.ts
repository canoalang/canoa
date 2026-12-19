export class Probe {
  #run: () => void;
  constructor(run: () => void) { this.#run = run; }
  get value(): number { this.#run(); return 1; }
  set value(_v: number) { this.#run(); }
  get next(): Probe { this.#run(); return this; }
}
export const made = (make: () => Probe): number => make().value;
