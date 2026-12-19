export function loadNote(id: number): Promise<string | undefined> {
  return new Promise((resolve) => { setTimeout(() => { resolve(id === 1 ? "note 1" : undefined); }, 5); });
}
export async function storeNote(text: string): Promise<number> {
  await Promise.resolve();
  if (text === "") throw new Error("empty");
  return text.length;
}
