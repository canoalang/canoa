let listener: () => void = () => {};
export const hook = {
  register(f: () => void): void { listener = f; },
  get size(): number { listener(); return 1; },
};
