export function isLimit(make: () => string): boolean {
  try {
    make();
    return false;
  } catch (error) {
    return error instanceof RangeError;
  }
}
